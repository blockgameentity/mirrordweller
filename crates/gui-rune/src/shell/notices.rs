//! What the shell tells the user without being asked: the game's troubles, a
//! queue that ended and a game that belongs to another account.

use serde_json::Value;

use super::slice;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default().trim()
}

/// The queue position is the one thing only an event tells.
pub fn queue(s: &mut State, payload: &Value) {
    let location = text(payload, "instanceLocation");
    let same = slice::read(s, |sh| {
        let waiting = text(&sh.live.queue, "instanceLocation");
        waiting.is_empty() || waiting == location
    });
    match text(payload, "kind") {
        "ready" => {
            if location.is_empty() {
                return;
            }
            if same {
                clear_queue(s);
            }
            let label = place(payload, location);
            s.ui.toasts.success(i18n::display_with(
                "status_bar.instance_queue_ready_to_join",
                &[("location", &label)],
            ));
        }
        "left" => {
            if same {
                clear_queue(s);
            }
        }
        _ => {
            s.instance_queue = payload
                .get("position")
                .and_then(Value::as_u64)
                .and_then(|position| u32::try_from(position).ok());
            let payload = payload.clone();
            slice::edit(s, |sh| sh.live.queue = payload);
        }
    }
}

fn place(payload: &Value, location: &str) -> String {
    let world = text(payload, "worldName");
    if world.is_empty() {
        return location.to_owned();
    }
    let access = crate::location::parse_location(location).access_type_name;
    let access = crate::accesstype::name(&access);
    if access.is_empty() { world.to_owned() } else { format!("{world} · {access}") }
}

fn clear_queue(s: &mut State) {
    s.instance_queue = None;
    slice::edit(s, |sh| sh.live.queue = Value::Null);
}

/// VRChat saying the user queues nowhere ends the wait.
pub fn current_user(s: &mut State, patch: &Value) {
    let ended = patch.get("queuedInstance").is_some_and(|it| it.as_str().unwrap_or("").is_empty());
    if ended {
        clear_queue(s);
    }
}

/// A crash, a relaunch that failed, or debug logging that has to be turned on.
pub fn game_client(s: &mut State, event: &Value) {
    let payload = &event["payload"];
    match text(event, "kind") {
        "notification" => {
            let line = format!("{}: {}", text(payload, "title"), text(payload, "message"));
            match text(payload, "level") {
                "error" => s.ui.toasts.error(line),
                _ => s.ui.toasts.warning(line),
            }
        }
        "debugLoggingOutcome" => {
            let check = payload["checkId"].as_u64().unwrap_or_default();
            if check <= slice::read(s, |sh| sh.debug_check) {
                return;
            }
            slice::edit(s, |sh| sh.debug_check = check);
            let error = text(payload, "error");
            if !error.is_empty() {
                tracing::warn!(%error, "VRChat debug logging");
            }
            if text(payload, "kind") == "needsUserAction" {
                s.ui.confirm = Some(Confirm::notice(
                    i18n::display("message.gamelog.debug_logging_title"),
                    i18n::display("message.gamelog.debug_logging_description"),
                ));
            }
        }
        _ => {}
    }
}

/// Warns when the game on this computer is another account's and isolation is
/// off, or this account's own and isolation is still on.
pub fn isolation_account(s: &mut State) {
    let me = s.store.me().to_owned();
    let (enabled, player, name, shown) = slice::read(s, |sh| {
        let state = &sh.live.ancillary["gameIsolationState"];
        let account = &state["localGameAccount"];
        (
            state["enabled"] == true,
            text(account, "userId").to_owned(),
            text(account, "displayName").to_owned(),
            sh.isolation_prompt.clone(),
        )
    });
    let known = !me.is_empty() && !player.is_empty();
    let other = player != me;
    if !known || other == enabled {
        if let Some((_, toast)) = &shown {
            s.ui.toasts.dismiss(*toast);
        }
        if !known && shown.is_some() {
            slice::edit(s, |sh| sh.isolation_prompt = None);
        }
        return;
    }
    let key = format!("{me}:{player}");
    if shown.as_ref().is_some_and(|(asked, _)| *asked == key) {
        return;
    }
    if let Some((_, toast)) = shown {
        s.ui.toasts.dismiss(toast);
    }
    let (title, detail, action) = if other {
        (
            i18n::display_with("game_isolation.prompt_other_account_title", &[("name", &name)]),
            "game_isolation.prompt_other_account_description",
            "game_isolation.menu_item",
        )
    } else {
        (
            i18n::display("game_isolation.prompt_own_account_title"),
            "game_isolation.prompt_own_account_description",
            "game_isolation.turn_off",
        )
    };
    let toast = s.ui.toasts.warning_action(
        format!("{title}. {}", i18n::display(detail)),
        i18n::display(action),
        |s, _| super::status::ask_isolation(s),
    );
    slice::edit(s, |sh| sh.isolation_prompt = Some((key, toast)));
}

#[cfg(test)]
#[path = "notices_tests.rs"]
mod tests;
