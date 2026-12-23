//! Keeping the shell's picture of the host current.
//!
//! The shell hears no events (see [`super::on_event`]), so once a second it
//! compares what its chrome shows of the host's snapshots, and lands it when that
//! changed.

use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use serde_json::{Value, json};

use super::slice;
use super::{config, dock, notices};
use crate::state::{Route, State};

/// Seconds between two landings when nothing changed: ages on screen move on.
const QUIET: u32 = 15;

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Starts the ticker and loads what does not depend on the account.
pub fn start(s: &mut State) {
    let first = slice::edit(s, |sh| {
        let first = !sh.started;
        sh.started = true;
        if first {
            sh.started_ms = now_ms();
        }
        first
    });
    if first {
        config::load(s);
        tick(s, true);
    }
}

/// What the chrome reads of the host's ancillary snapshot.
const ANCILLARY: [&str; 9] = [
    "appUpdateStatus",
    "dataDirMigrationCurrentStatus",
    "desktopWidgetState",
    "gameIsolationState",
    "gameProcessSnapshot",
    "mutualGraphFetchStatus",
    "notificationDoNotDisturbState",
    "nowPlaying",
    "profileBackupCurrentStatus",
];

/// Only the parts the chrome shows: the rest counts seconds and events, and would
/// be news every time.
fn shown_of(mut value: Value) -> Value {
    if let Some(all) = value["ancillary"].as_object_mut() {
        all.retain(|key, _| ANCILLARY.contains(&key.as_str()));
    }
    if let Some(chatbox) = value["chatboxStatus"].as_object_mut() {
        chatbox.remove("pageElapsedSeconds");
    }
    value
}

/// Feeds what is written to a hasher.
struct Digest(DefaultHasher);

impl std::io::Write for Digest {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Tells two snapshots apart without keeping the older one.
fn digest(value: &Value) -> Result<u64, String> {
    let mut digest = Digest(DefaultHasher::new());
    serde_json::to_writer(&mut digest, value).map_err(|error| error.to_string())?;
    Ok(digest.0.finish())
}

/// `drew` says whether the last landing drew the window.
fn tick(s: &mut State, drew: bool) {
    let (last, touched, more) =
        slice::read(s, |sh| (sh.snapshot, Arc::clone(&sh.touched), Arc::clone(&sh.more)));
    s.backend.call_if(
        "shell_tick",
        move |host| async move {
            for waited in 1.. {
                tokio::time::sleep(Duration::from_secs(1)).await;
                let value = shown_of(json!({
                    "runtime": host.backend_runtime_status_snapshot(),
                    "ancillary": host.ancillary_runtime_snapshot().await,
                    "vrcStatus": host.vrc_status_snapshot(),
                    "chatboxStatus": host.chatbox().status(),
                    "chatboxConfig": host.chatbox().editor_state().config,
                    "proxy": host.proxy_url(),
                    "gameLocation": host.current_log_location_snapshot(),
                    "collectionImport": host.shared_collection_import_status(),
                }));
                let digest = digest(&value)?;
                // Ages on screen move on without news.
                let draw = digest != last || waited >= QUIET;
                if draw || touched.load(Relaxed) > u32::from(drew) || more.swap(false, Relaxed) {
                    return Ok::<_, String>(Some((value, digest, draw)));
                }
            }
            Ok(None)
        },
        |s, result, _tx| {
            let mut draw = false;
            if let Ok(Some((value, digest, news))) = result {
                draw = news;
                slice::edit(s, |sh| sh.snapshot = digest);
                draw |= land(s, value);
            }
            slice::read(s, |sh| sh.touched.store(0, Relaxed));
            s.ui.images.tidy(false);
            s.features.profile.kept.sweep();
            s.features.worldview.kept.sweep();
            s.features.groupview.kept.sweep();
            s.features.avatarview.kept.sweep();
            tick(s, draw);
            draw
        },
    );
}

/// Whether `every` seconds have passed since `what` was last due.
fn due(s: &mut State, what: &'static str, every: i64) -> bool {
    let now = now_ms();
    slice::edit(s, |sh| {
        let ready = sh.due.get(what).is_none_or(|at| now - at >= every * 1000 - 500);
        if ready {
            sh.due.insert(what, now);
        }
        ready
    })
}

/// Whether anything but the snapshots changed on screen.
fn land(s: &mut State, mut value: Value) -> bool {
    let mut take = |key: &str| value.get_mut(key).map(Value::take).unwrap_or_default();
    let (mut runtime, ancillary) = (take("runtime"), take("ancillary"));
    let (vrc_status, chatbox_status, chatbox_config) =
        (take("vrcStatus"), take("chatboxStatus"), take("chatboxConfig"));
    let (proxy, game_location) = (take("proxy"), take("gameLocation"));
    let collection_import = take("collectionImport");
    s.uptime_ms = now_ms() - slice::read(s, |sh| sh.started_ms);
    slice::edit(s, |sh| {
        sh.dwell = dwell_of(&runtime["friendLocationTimes"].take());
        let phase = &runtime["authenticatedRuntimePhase"];
        if phase["realtime"]["status"] == "ready" {
            sh.connected_at = phase["updatedAt"].as_str().unwrap_or_default().to_owned();
        }
        sh.live.runtime = runtime;
        sh.live.ancillary = ancillary;
        sh.live.vrc_status = vrc_status;
        sh.live.chatbox_status = chatbox_status;
        sh.live.chatbox_config = chatbox_config;
        sh.live.proxy_server = proxy.as_str().unwrap_or_default().to_owned();
        sh.live.proxy_enabled = !proxy.is_null();
        sh.live.game_location = game_location;
        sh.live.collection_import = collection_import;
    });
    let account = s.store.me().to_owned();
    let switched = account != slice::read(s, |sh| sh.account.clone());
    if switched {
        slice::edit(s, |sh| sh.account = account.clone());
        // What another account saw is not this one's.
        s.features.profile.kept = Default::default();
        s.features.worldview.kept = Default::default();
        s.features.groupview.kept = Default::default();
        s.features.avatarview.kept = Default::default();
        if !account.is_empty() {
            account_changed(s);
            super::ahead::pages(s);
        }
    }
    config::persist_window(s);
    notices::isolation_account(s);
    // Other pages write config rows too; pick them up without a restart.
    if due(s, "config", 30) {
        config::load(s);
    }
    if !account.is_empty() {
        if due(s, "players", 5) {
            players(s);
        }
        dock::places::request(s);
        dock::looks::want(s);
        name_own_group(s);
        if let Some(user) = s.store.session.as_ref().map(|it| it.user.clone()) {
            slice::edit(s, |sh| dock::facts::expire_self_copy(sh, &user));
        }
        let worlds: Vec<String> = s
            .side_panel_layout
            .iter()
            .filter(|it| it.visible())
            .filter_map(|it| match it {
                crate::sidepanel::TabItem::WorldRooms { world_id, .. } => Some(world_id.clone()),
                _ => None,
            })
            .collect();
        for world in worlds {
            dock::rooms::refresh(s, &world, false);
        }
        if due(s, "saved groups", 10) {
            dock::groups_data::load_saved(s);
        }
        if due(s, "groups", 300) {
            dock::groups_data::refresh(s);
        }
    }
    switched
}

/// The header links the group of the user's own instance by name.
fn name_own_group(s: &mut State) {
    let Some(group) = slice::read(s, |sh| {
        let tag = dock::facts::myself(s, sh).map(|me| dock::facts::of(&me, sh))?;
        let group = crate::location::parse_location(&tag.location).group_id?;
        (sh.self_group != group).then_some(group)
    }) else {
        return;
    };
    slice::edit(s, |sh| sh.self_group = group.clone());
    dock::groups_data::name_groups(s, vec![group]);
}

fn account_changed(s: &mut State) {
    slice::edit(s, |sh| {
        sh.group_instances.clear();
        sh.saved_groups.clear();
        sh.rooms.clear();
        sh.profiles.clear();
        sh.connected_at.clear();
        sh.groups_loaded = false;
    });
    config::load(s);
    dock::groups_data::refresh(s);
    dock::groups_data::load_saved(s);
    dock::places::load_last_seen(s);
}

fn players(s: &mut State) {
    s.backend.blocking_if(
        "app__player_list_current_snapshot",
        |host| Ok::<_, String>(json!(host.current_player_list_snapshot(""))),
        |s, result, _tx| {
            let Ok(value) = result else { return false };
            slice::edit(s, |sh| {
                let changed = sh.live.players != value;
                sh.live.players = value;
                changed
            })
        },
    );
}

fn dwell_of(times: &Value) -> std::collections::HashMap<String, (String, Option<i64>, bool)> {
    times
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = entry.get("userId")?.as_str()?.to_owned();
            let location = entry.get("location")?.as_str()?.to_owned();
            let since = entry.get("sinceMs").and_then(Value::as_i64).filter(|ms| *ms > 0);
            let local = entry.get("source").and_then(Value::as_str) == Some("gameLog");
            Some((id, (location, since, local)))
        })
        .collect()
}

/// What the shell alone says or shows about an event.
pub fn on_event(s: &mut State, event: &crate::backend::events::Event, _tx: &mut rune::Tx) {
    match event.name.as_str() {
        "realtimeInstanceQueueProjection" => notices::queue(s, &event.payload),
        "realtimeCurrentUserProjection" => notices::current_user(s, &event.payload["patch"]),
        "gameClientEvent" => notices::game_client(s, &event.payload),
        "realtimeFriendProjection" => friend_log_dot(s, &event.payload),
        "runtimeGroupInstancesProjection" => dock::groups_data::pushed(s, &event.payload),
        _ => {}
    }
}

/// A new friend log entry puts a dot on its section until it is opened.
fn friend_log_dot(s: &mut State, payload: &Value) {
    if payload["friendLogChanged"].as_bool() != Some(true)
        || !slice::read(s, |sh| config::flag(sh, "friendLogNotificationDot", true))
        || s.visible_route() == Route::FriendLog
        || s.notified_keys.iter().any(|key| key == "friend-log")
    {
        return;
    }
    s.notified_keys.push("friend-log".into());
}
