//! The segment of the live updates (VRChat's WebSocket): connected, or how long until it tries again.

use rune::El;
use rune_kit::Kit;
use serde_json::Value;

use super::{pressable, segment};
use crate::i18n;
use crate::shell::slice;
use crate::state::State;
use crate::statusbar::format_status_date;
use crate::ui::status_color;

/// Under this the countdown says "soon" instead of counting.
const SOON: i64 = 5;

/// The words for a lost connection, as `realtimeRecoveryLabel` picks them.
fn recovery(waiting: bool, retry_at: Option<i64>, now: i64, reconnecting: bool) -> String {
    match retry_at.filter(|_| waiting) {
        Some(at) => {
            let seconds = (at - now + 999).div_euclid(1000);
            if seconds > SOON {
                i18n::display_with("status_bar.realtime_retry_in", &[("seconds", &seconds.to_string())])
            } else {
                i18n::display("status_bar.realtime_retry_soon")
            }
        }
        None if reconnecting => i18n::display("status_bar.realtime_reconnecting"),
        None => i18n::display("status_bar.realtime_connecting"),
    }
}

pub fn build(s: &State, k: &Kit) -> El {
    let link = &s.store.connection;
    let phase = slice::read(s, |sh| sh.live.runtime["authenticatedRuntimePhase"].clone());
    let text = |pointer: &str| phase.pointer(pointer).and_then(Value::as_str).unwrap_or_default();
    let lost = link.interrupted && !link.realtime;
    let waiting = text("/realtime/status") == "retryWaiting";
    let color = match (lost, link.realtime) {
        (true, _) => k.c.danger.icon,
        (false, true) => status_color("active"),
        (false, false) => k.c.icon_faint,
    };
    let since = text("/realtimeHealth/disconnectedAt");
    let retry_at = chrono::DateTime::parse_from_rfc3339(text("/realtimeHealth/retryAt"))
        .ok()
        .map(|at| at.timestamp_millis());
    let next = lost.then(|| recovery(waiting, retry_at, crate::shell::sync::now_ms(), !since.is_empty()));
    let name = i18n::display("status_bar.realtime_connection");
    let words = next.as_ref().map_or_else(|| name.clone(), |next| format!("{name} · {next}"));
    let socket = i18n::display(if link.realtime {
        "status_bar.ws_connected"
    } else {
        "status_bar.ws_disconnected"
    });
    let mut detail = vec![
        i18n::t("ui.shell.live_updates_about", "Changes to your friends arrive as they happen"),
        format!("WebSocket {socket}"),
    ];
    detail.extend(next);
    if lost && !since.is_empty() {
        detail.push(i18n::display_with(
            "status_bar.realtime_disconnected_since",
            &[("time", &format_status_date(Some(since)))],
        ));
    }
    let connected = slice::read(s, |sh| sh.connected_at.clone());
    if !connected.is_empty() {
        detail.push(i18n::display_with(
            "status_bar.realtime_last_connected",
            &[("time", &format_status_date(Some(&connected)))],
        ));
    }
    let error = text("/realtime/lastError");
    if lost && !error.is_empty() {
        detail.push(i18n::display_with("status_bar.realtime_reason", &[("reason", error)]));
    }
    let mut out = segment(k, "status-ws", Some(color), words);
    if lost && waiting {
        detail.push(i18n::display("status_bar.realtime_retry_now"));
        out = pressable(k, out).on_press(|s: &mut State| {
            s.backend.send("app__realtime_retry_now", |host| async move {
                host.retry_realtime_now();
                Ok::<_, String>(())
            });
        });
    }
    out.help(detail.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_countdown_gives_way_to_soon_and_then_to_reconnecting() {
        assert!(recovery(true, Some(12_000), 0, true).contains("12"));
        assert_eq!(recovery(true, Some(5_000), 0, true), i18n::display("status_bar.realtime_retry_soon"));
        assert_eq!(recovery(false, Some(12_000), 0, true), i18n::display("status_bar.realtime_reconnecting"));
        assert_eq!(recovery(false, None, 0, false), i18n::display("status_bar.realtime_connecting"));
    }
}
