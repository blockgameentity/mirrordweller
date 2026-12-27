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
const QUIET: u32 = 30;
/// Polling cadence when the window is visible vs hidden in the tray.
const VISIBLE_POLL_SECS: u64 = 2;
const HIDDEN_POLL_SECS: u64 = 10;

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

/// Tells two snapshots apart without allocating a `serde_json::Value` tree.
fn digest<T: serde::Serialize>(value: &T) -> Result<u64, String> {
    let mut digest = Digest(DefaultHasher::new());
    serde_json::to_writer(&mut digest, value).map_err(|error| error.to_string())?;
    Ok(digest.0.finish())
}

enum TickWake {
    /// Snapshot digest changed: land the new snapshot and run periodic work.
    Changed { value: Value, digest: u64, draw: bool, visible: bool },
    /// Snapshot unchanged, but visible ages or explicit prefetch/housekeeping is due.
    Quiet { draw: bool, visible: bool, run_periodic: bool },
}

/// `drew` says whether the last landing drew the window.
fn tick(s: &mut State, drew: bool) {
    let (last, touched, more) =
        slice::read(s, |sh| (sh.snapshot, Arc::clone(&sh.touched), Arc::clone(&sh.more)));
    s.backend.call_if(
        "shell_tick",
        move |host| async move {
            let mut waited_secs = 0u32;
            loop {
                let visible = host.app().is_visible();
                let step = if visible { VISIBLE_POLL_SECS } else { HIDDEN_POLL_SECS };
                tokio::time::sleep(Duration::from_secs(step)).await;
                waited_secs = waited_secs.saturating_add(step as u32);
                let visible = host.app().is_visible();
                let mut chatbox_status = host.chatbox().status();
                // Elapsed seconds tick constantly; ignore them when deciding if chrome changed.
                if let Some(status) = chatbox_status.as_mut() {
                    status.page_elapsed_seconds = None;
                }
                #[derive(serde::Serialize)]
                #[serde(rename_all = "camelCase")]
                struct ChromePoll<'a, R, A, V, CS, CC, GL, CI> {
                    runtime: R,
                    ancillary: A,
                    vrc_status: V,
                    chatbox_status: CS,
                    chatbox_config: CC,
                    proxy: Option<&'a str>,
                    game_location: GL,
                    collection_import: CI,
                }
                let poll = ChromePoll {
                    runtime: host.backend_runtime_status_snapshot(),
                    ancillary: host.shell_chrome_ancillary_snapshot(),
                    vrc_status: host.vrc_status_snapshot(),
                    chatbox_status,
                    chatbox_config: host.chatbox().editor_state().config,
                    proxy: host.proxy_url(),
                    game_location: host.current_log_location_snapshot(),
                    collection_import: host.shared_collection_import_status(),
                };
                let digest = digest(&poll)?;
                let changed = digest != last;
                // Ages on screen move on without news, only while the window is visible.
                let quiet_due = waited_secs >= QUIET;
                let draw = visible && (changed || quiet_due);
                let wants_more = more.swap(false, Relaxed);
                let was_touched = touched.load(Relaxed) > u32::from(drew);
                if changed {
                    let value = serde_json::to_value(poll).map_err(|error| error.to_string())?;
                    return Ok::<_, String>(TickWake::Changed { value, digest, draw, visible });
                }
                if draw || wants_more || was_touched {
                    return Ok::<_, String>(TickWake::Quiet {
                        draw,
                        visible,
                        run_periodic: draw || wants_more,
                    });
                }
            }
        },
        |s, result, _tx| {
            let mut draw = false;
            match result {
                Ok(TickWake::Changed { value, digest, draw: news, visible }) => {
                    slice::edit_ui(s, |sh| sh.snapshot = digest);
                    let landed = land(s, Some(value));
                    draw = visible && (news || landed);
                }
                Ok(TickWake::Quiet { draw: news, visible, run_periodic }) => {
                    let landed = if run_periodic {
                        land(s, None)
                    } else {
                        config::persist_window(s);
                        false
                    };
                    draw = visible && (news || landed);
                }
                Err(_) => {}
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
    slice::edit_ui(s, |sh| {
        let ready = sh.due.get(what).is_none_or(|at| now - at >= every * 1000 - 500);
        if ready {
            sh.due.insert(what, now);
        }
        ready
    })
}

/// Whether anything but the snapshots changed on screen.
fn land(s: &mut State, value: Option<Value>) -> bool {
    s.uptime_ms = now_ms() - slice::read(s, |sh| sh.started_ms);
    if let Some(mut value) = value {
        let mut take = |key: &str| value.get_mut(key).map(Value::take).unwrap_or_default();
        let (mut runtime, ancillary) = (take("runtime"), take("ancillary"));
        let (vrc_status, chatbox_status, chatbox_config) =
            (take("vrcStatus"), take("chatboxStatus"), take("chatboxConfig"));
        let (proxy, game_location) = (take("proxy"), take("gameLocation"));
        let collection_import = take("collectionImport");
        slice::edit_ui(s, |sh| {
            let next_dwell = dwell_of(&runtime["friendLocationTimes"].take());
            let phase = &runtime["authenticatedRuntimePhase"];
            let mut changed = sh.dwell != next_dwell;
            if changed {
                sh.dwell = next_dwell;
            }
            if phase["realtime"]["status"] == "ready" {
                let next_connected = phase["updatedAt"].as_str().unwrap_or_default();
                if sh.connected_at != next_connected {
                    next_connected.clone_into(&mut sh.connected_at);
                    changed = true;
                }
            }
            let next_proxy_server = proxy.as_str().unwrap_or_default();
            let next_proxy_enabled = !proxy.is_null();
            if sh.live.runtime != runtime
                || sh.live.ancillary != ancillary
                || sh.live.vrc_status != vrc_status
                || sh.live.chatbox_status != chatbox_status
                || sh.live.chatbox_config != chatbox_config
                || sh.live.proxy_server != next_proxy_server
                || sh.live.proxy_enabled != next_proxy_enabled
                || sh.live.game_location != game_location
                || sh.live.collection_import != collection_import
            {
                sh.live.runtime = runtime;
                sh.live.ancillary = ancillary;
                sh.live.vrc_status = vrc_status;
                sh.live.chatbox_status = chatbox_status;
                sh.live.chatbox_config = chatbox_config;
                next_proxy_server.clone_into(&mut sh.live.proxy_server);
                sh.live.proxy_enabled = next_proxy_enabled;
                sh.live.game_location = game_location;
                sh.live.collection_import = collection_import;
                changed = true;
            }
            if changed {
                sh.rev = sh.rev.wrapping_add(1);
            }
        });
    }
    let switched = settle_account(s);
    let account = s.store.me().to_owned();
    config::persist_window(s);
    notices::isolation_account(s);
    // Other pages write config rows too; pick them up without a restart.
    if due(s, "config", 30) {
        config::load(s);
    }
    if !account.is_empty() {
        let should_poll_players = slice::read(s, |sh| {
            sh.live.ancillary["gameProcessSnapshot"]["isRunning"].as_bool().unwrap_or(true)
                || sh.live.players.as_array().is_some_and(|rows| !rows.is_empty())
        });
        if should_poll_players && due(s, "players", 10) {
            players(s);
        }
        dock::places::request(s);
        dock::looks::want(s);
        name_own_group(s);
        if slice::read(s, |sh| sh.self_extra.is_object()) {
            if let Some(user_rev) = s.store.session.as_ref().map(|it| it.user_rev) {
                slice::edit_ui(s, |sh| {
                    if dock::facts::expire_self_copy(sh, user_rev) {
                        sh.rev = sh.rev.wrapping_add(1);
                    }
                });
            }
        }
        if s.side_panel_layout.iter().any(|it| {
            it.visible() && matches!(it, crate::sidepanel::TabItem::WorldRooms { .. })
        }) {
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
        }
        if due(s, "saved groups", 60) {
            dock::groups_data::load_saved(s);
        }
        if due(s, "groups", 300) {
            dock::groups_data::refresh(s);
        }
    }
    switched
}

/// Lets go of what belonged to the account before this one; true when it changed. What
/// arrives for the new account has to wait for this, or it is thrown out with the rest.
pub(super) fn settle_account(s: &mut State) -> bool {
    let account = s.store.me().to_owned();
    if slice::read(s, |sh| sh.account == account) {
        return false;
    }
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
    true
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
    // The regular looks count from here, so that nothing is asked for twice.
    let now = now_ms();
    slice::edit_ui(s, |sh| {
        sh.due.insert("groups", now);
        sh.due.insert("saved groups", now);
    });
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
            slice::edit_ui(s, |sh| {
                let changed = sh.live.players != value;
                if changed {
                    sh.live.players = value;
                    sh.rev = sh.rev.wrapping_add(1);
                }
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
    crate::features::desktop::app::poke();
}
