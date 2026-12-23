//! Keeping the shell's picture of the host current.
//!
//! The shell hears no events (see [`super::on_event`]), so once a second it
//! reads the host's snapshots, which carry nearly everything its chrome shows.

use std::time::Duration;

use serde_json::{Value, json};

use super::slice;
use super::{config, dock, notices};
use crate::state::{Route, State};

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
        tick(s);
    }
}

fn tick(s: &mut State) {
    s.backend.call(
        "shell_tick",
        |host| async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            Ok::<_, String>(json!({
                "combined": host.backend_runtime_combined_snapshot(),
                "ancillary": host.ancillary_runtime_snapshot().await,
                "vrcStatus": host.vrc_status_snapshot(),
                "chatboxStatus": host.chatbox().status(),
                "chatboxConfig": host.chatbox().editor_state().config,
                "proxy": host.proxy_url(),
                "gameLocation": host.current_log_location_snapshot(),
                "collectionImport": host.shared_collection_import_status(),
            }))
        },
        |s, result, _tx| {
            if let Ok(value) = result {
                land(s, value);
            }
            tick(s);
        },
    );
}

fn land(s: &mut State, mut value: Value) {
    let mut take = |key: &str| value.get_mut(key).map(Value::take).unwrap_or_default();
    let (combined, ancillary) = (take("combined"), take("ancillary"));
    let (vrc_status, chatbox_status, chatbox_config) =
        (take("vrcStatus"), take("chatboxStatus"), take("chatboxConfig"));
    let (proxy, game_location) = (take("proxy"), take("gameLocation"));
    let collection_import = take("collectionImport");
    s.uptime_ms = now_ms() - slice::read(s, |sh| sh.started_ms);
    let ticks = slice::edit(s, |sh| {
        sh.ticks += 1;
        sh.dwell = dwell_of(&combined);
        let phase = &combined["authenticatedRuntimePhase"];
        if phase["realtime"]["status"] == "ready" {
            sh.connected_at = phase["updatedAt"].as_str().unwrap_or_default().to_owned();
        }
        sh.live.combined = combined;
        sh.live.ancillary = ancillary;
        sh.live.vrc_status = vrc_status;
        sh.live.chatbox_status = chatbox_status;
        sh.live.chatbox_config = chatbox_config;
        sh.live.proxy_server = proxy.as_str().unwrap_or_default().to_owned();
        sh.live.proxy_enabled = !proxy.is_null();
        sh.live.game_location = game_location;
        sh.live.collection_import = collection_import;
        sh.ticks
    });
    let account = s.store.me().to_owned();
    if account != slice::read(s, |sh| sh.account.clone()) {
        slice::edit(s, |sh| sh.account = account.clone());
        if !account.is_empty() {
            account_changed(s);
        }
    }
    config::persist_window(s);
    notices::isolation_account(s);
    // Other pages write config rows too; pick them up without a restart.
    if ticks % 30 == 0 {
        config::load(s);
    }
    if !account.is_empty() {
        if ticks % 5 == 1 {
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
        if ticks % 3 == 0 {
            dock::groups_data::load_saved(s);
        }
        if ticks % 300 == 0 {
            dock::groups_data::refresh(s);
        }
    }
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
        sh.recorder = Default::default();
        sh.connected_at.clear();
        sh.groups_loaded = false;
    });
    config::load(s);
    dock::groups_data::refresh(s);
    dock::groups_data::load_saved(s);
    dock::places::load_last_seen(s);
    crate::shell::status::record::ask(s);
}

fn players(s: &mut State) {
    s.backend.blocking(
        "app__player_list_current_snapshot",
        |host| Ok::<_, String>(json!(host.current_player_list_snapshot(""))),
        |s, result, _tx| {
            if let Ok(value) = result {
                slice::edit(s, |sh| sh.live.players = value);
            }
        },
    );
}

fn dwell_of(combined: &Value) -> std::collections::HashMap<String, (String, Option<i64>, bool)> {
    combined
        .get("friendLocationTimes")
        .and_then(Value::as_array)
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
        "feedLoggerHealth" => {
            let probe = event.payload.clone();
            slice::edit(s, |sh| sh.recorder.probe = probe);
        }
        "feedLoggerSync" => slice::edit(s, |sh| sh.recorder.synced(&event.payload)),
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
