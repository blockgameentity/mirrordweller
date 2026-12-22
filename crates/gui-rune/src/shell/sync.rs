//! Keeping the shell's picture of the host current.
//!
//! The shell hears no events (see [`super::on_event`]), so once a second it
//! reads the host's snapshots, which carry nearly everything its chrome shows.

use std::time::Duration;

use serde_json::{Value, json};

use super::slice;
use super::{config, dock};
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
    s.uptime_ms = now_ms() - slice::read(s, |sh| sh.started_ms);
    let ticks = slice::edit(s, |sh| {
        sh.ticks += 1;
        sh.dwell = dwell_of(&combined);
        sh.live.combined = combined;
        sh.live.ancillary = ancillary;
        sh.live.vrc_status = vrc_status;
        sh.live.chatbox_status = chatbox_status;
        sh.live.chatbox_config = chatbox_config;
        sh.live.proxy_server = proxy.as_str().unwrap_or_default().to_owned();
        sh.live.proxy_enabled = !proxy.is_null();
        sh.live.game_location = game_location;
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
    // Other pages write config rows too; pick them up without a restart.
    if ticks % 30 == 0 {
        config::load(s);
    }
    if !account.is_empty() {
        if ticks % 5 == 1 {
            players(s);
        }
        dock::places::request(s);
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
        if ticks % 300 == 0 {
            dock::groups_data::refresh(s);
        }
    }
}

fn account_changed(s: &mut State) {
    slice::edit(s, |sh| {
        sh.group_instances.clear();
        sh.saved_groups.clear();
        sh.rooms.clear();
        sh.profiles.clear();
        sh.groups_loaded = false;
    });
    config::load(s);
    dock::groups_data::refresh(s);
    dock::groups_data::load_saved(s);
    dock::places::load_last_seen(s);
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

/// The queue position is the one thing only an event tells.
pub fn on_event(s: &mut State, event: &crate::backend::events::Event, _tx: &mut rune::Tx) {
    match event.name.as_str() {
        "realtimeInstanceQueueProjection" => queue(s, event),
        "realtimeFriendProjection" => friend_log_dot(s, &event.payload),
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

fn queue(s: &mut State, event: &crate::backend::events::Event) {
    let queued = event.payload.get("kind").and_then(Value::as_str) != Some("left");
    s.instance_queue = queued
        .then(|| event.payload.get("position").and_then(Value::as_u64))
        .flatten()
        .and_then(|position| u32::try_from(position).ok());
    let payload = if queued { event.payload.clone() } else { Value::Null };
    slice::edit(s, |sh| sh.live.queue = payload);
}
