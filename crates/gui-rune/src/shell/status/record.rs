//! The offline recorder's light: whether it is recording, and a catch-up in
//! progress.

use std::time::Duration;

use rune::El;
use rune_kit::Kit;
use serde_json::Value;

use crate::i18n;
use crate::shell::slice;
use crate::state::State;
use crate::ui::{icons, status_color};

/// How long the tick stays up after a catch-up.
const DONE: Duration = Duration::from_millis(2400);

#[derive(Debug, Clone, Default)]
pub struct Recorder {
    /// The recorder's last answer, as `feedLoggerHealth` carries it.
    pub probe: Value,
    /// `(phase, frames)` while history is being filled in.
    pub progress: Option<(String, u64)>,
    pub finished: Option<std::time::Instant>,
    pub failed: bool,
}

impl Recorder {
    pub fn synced(&mut self, payload: &Value) {
        let state = payload["state"].as_str().unwrap_or_default();
        self.progress = matches!(state, "pulling" | "writing")
            .then(|| (state.to_owned(), payload["frames"].as_u64().unwrap_or_default()));
        self.finished = (state == "finished").then(std::time::Instant::now);
        self.failed = state == "failed";
    }
}

/// How worried to be, and the message saying why; React's `resolveOfflineRecordHealth`.
fn health(probe: &Value, account: &str) -> Option<(u8, &'static str)> {
    let found = match probe["state"].as_str()? {
        "notConfigured" => return None,
        "connected" => {
            let session = probe.pointer("/status/session/state")?.as_str()?;
            let other = probe.pointer("/status/accountId").and_then(Value::as_str);
            if session != "noCredentials" && other.is_some_and(|id| !id.is_empty() && id != account) {
                return Some((1, "account_mismatch"));
            }
            match session {
                "recording" => (0, "recording"),
                "loggingIn" => (1, "logging_in"),
                "reconnecting" => (1, "reconnecting"),
                "awaitingTwoFactor" => (2, "two_factor"),
                "noCredentials" => (2, "no_credentials"),
                "loginFailed" => (2, "login_failed"),
                _ => return None,
            }
        }
        "unreachable" => (2, "unreachable"),
        "unauthorized" => (2, "unauthorized"),
        "clientTooOld" => (2, "client_too_old"),
        "loggerTooOld" => (2, "logger_too_old"),
        "betaRecorder" => (2, "beta_recorder"),
        "badResponse" => (1, "bad_response"),
        _ => return None,
    };
    Some(found)
}

/// Asks the recorder once; later answers arrive as events.
pub fn ask(s: &mut State) {
    s.backend.call(
        "app__feed_logger_status",
        |host| async move {
            let probe = host.feed_logger().probe().await.map_err(|e| e.to_string())?;
            serde_json::to_value(probe).map_err(|e| e.to_string())
        },
        |s, result: Result<Value, String>, _tx| {
            if let Ok(probe) = result {
                slice::edit(s, |sh| sh.recorder.probe = probe);
            }
        },
    );
}

pub fn light(s: &State, k: &Kit) -> Option<El> {
    if s.store.me().is_empty() {
        return None;
    }
    let found = slice::read(s, |sh| sh.recorder.clone());
    let state = health(&found.probe, s.store.me());
    let inactive = matches!(found.probe["state"].as_str(), None | Some("notConfigured"))
        || found.probe.pointer("/status/session/state").and_then(Value::as_str) == Some("noCredentials");
    let level = if found.failed { 2 } else { state.map_or(0, |(level, _)| level) };
    let glyph = if found.progress.is_some() {
        &icons::CLOUD_SYNC
    } else if found.finished.is_some_and(|at| at.elapsed() < DONE) {
        &icons::CLOUD_CHECK
    } else if inactive {
        &icons::CLOUD_OFF
    } else if level > 0 {
        &icons::CLOUD_ALERT
    } else {
        &icons::CLOUD
    };
    let color = match (inactive, level) {
        (false, 1) => status_color("ask me"),
        (false, 2) => status_color("busy"),
        _ => k.c.icon_muted,
    };
    let mut detail = vec![i18n::display("offline_record.header")];
    detail.push(state.map_or_else(
        || i18n::display("offline_record.tools_description"),
        |(_, key)| i18n::display(&format!("offline_record.health.{key}")),
    ));
    let progress = found.progress.map(|(phase, frames)| {
        i18n::display_with(
            &format!("offline_record.status_bar.{phase}"),
            &[("count", &frames.to_string())],
        )
    });
    Some(
        super::pressable(k, rune::row().key("status-record"))
            .label(i18n::display("offline_record.header"))
            .help(detail.join("\n"))
            .h_full()
            .px(6.0)
            .gap(6.0)
            .items_center()
            .radius(4.0)
            .child(rune::icon(glyph, 14.0).color(color))
            .children(progress.map(|words| rune::text(words).font(k.ty.small).color(k.c.text_muted)))
            .on_press_tx(|s: &mut State, tx| {
                crate::features::tooldialogs::open(s, "offline-record", tx);
            }),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn health_follows_the_recorder_and_the_account() {
        let at = |session: &str, account: &str| {
            json!({ "state": "connected", "status": { "accountId": account, "session": { "state": session } } })
        };
        assert_eq!(health(&at("recording", "usr_a"), "usr_a"), Some((0, "recording")));
        assert_eq!(health(&at("recording", "usr_b"), "usr_a"), Some((1, "account_mismatch")));
        assert_eq!(health(&at("loginFailed", "usr_a"), "usr_a"), Some((2, "login_failed")));
        assert_eq!(health(&json!({ "state": "unreachable" }), "usr_a"), Some((2, "unreachable")));
        assert_eq!(health(&json!({ "state": "notConfigured" }), "usr_a"), None);
    }
}
