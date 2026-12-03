//! The pure service helpers, ported from `src/services/`.
//!
//! Only the parts of the services layer that are functions over data: the
//! auth-attempt guard, the chatbox status label, the startup-services status
//! line, and the maintenance timing constants. Anything that calls a command,
//! a network or a store is left where it is until the runtime exists.

/// `AuthAttempt`: a counter the auth flows compare against to detect that a
/// newer attempt superseded them.
pub type AuthAttempt = u64;

/// `AuthAttemptSupersededError`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthAttemptSuperseded;

impl std::fmt::Display for AuthAttemptSuperseded {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Authentication was superseded by a newer action.")
    }
}

impl std::error::Error for AuthAttemptSuperseded {}

/// The counter `beginAuthAttempt` bumps. The service keeps one per session.
#[derive(Debug, Clone, Copy, Default)]
pub struct AuthAttempts {
    current: AuthAttempt,
}

impl AuthAttempts {
    /// `beginAuthAttempt`: bump and hand back the new attempt.
    pub fn begin(&mut self) -> AuthAttempt {
        self.current += 1;
        self.current
    }

    /// `isCurrentAuthAttempt`.
    #[must_use]
    pub fn is_current(&self, attempt: AuthAttempt) -> bool {
        attempt == self.current
    }

    /// `ensureCurrentAuthAttempt`: the superseded attempt is an error.
    pub fn ensure_current(&self, attempt: AuthAttempt) -> Result<(), AuthAttemptSuperseded> {
        if self.is_current(attempt) {
            Ok(())
        } else {
            Err(AuthAttemptSuperseded)
        }
    }

    /// The newest attempt, which a fresh session starts without.
    #[must_use]
    pub fn current(&self) -> AuthAttempt {
        self.current
    }
}

/// `ChatboxStatus`: the pause reason and the activity the label reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatboxStatus {
    pub pause_reason: Option<ChatboxPauseReason>,
    pub activity: ChatboxActivity,
}

/// `ChatboxStatus['pauseReason']`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatboxPauseReason {
    Disabled,
    Isolated,
    GameNotRunning,
}

/// `ChatboxStatus['activity']`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatboxActivity {
    Off,
    Status,
    Manual,
    Afk,
}

/// `chatboxStatusLabelKey`: the pause reason wins over the activity, and an
/// unknown activity has no key at all — the source returns `undefined` there.
#[must_use]
pub fn chatbox_status_label_key(status: ChatboxStatus) -> Option<&'static str> {
    if let Some(reason) = status.pause_reason {
        return Some(match reason {
            ChatboxPauseReason::Disabled => "view.tools.chatbox.status.off",
            ChatboxPauseReason::Isolated => "view.tools.chatbox.status.isolated",
            ChatboxPauseReason::GameNotRunning => "view.tools.chatbox.status.game_not_running",
        });
    }
    Some(match status.activity {
        ChatboxActivity::Off => "view.tools.chatbox.status.off",
        ChatboxActivity::Status => "view.tools.chatbox.status.showing",
        ChatboxActivity::Manual => "view.tools.chatbox.status.manual",
        ChatboxActivity::Afk => "view.tools.chatbox.status.afk",
    })
}

/// The chatbox status label itself, or an empty string when there is no key.
#[must_use]
pub fn chatbox_status_label(status: ChatboxStatus) -> &'static str {
    chatbox_status_label_key(status).map_or("", crate::i18n::label)
}

/// `UPDATE_READY_TOAST_DURATION_MS`.
pub const UPDATE_READY_TOAST_DURATION_MS: u64 = 4000;

/// `joinPendingItems`: `a`, `a and b`, `a, b, and c`.
#[must_use]
pub fn join_pending_items(items: &[&str]) -> String {
    match items.len() {
        0 => String::new(),
        1 => items[0].to_owned(),
        2 => format!("{} and {}", items[0], items[1]),
        _ => {
            let (last, rest) = items.split_last().expect("the arm guarantees an element");
            format!("{}, and {}", rest.join(", "), last)
        }
    }
}

/// What the startup banner reads: the services still running.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StartupSignals {
    pub friends_loaded: bool,
    pub pipeline_connected: bool,
    pub favorites_loaded: bool,
}

/// `getPendingStartupServices`: the names of the services still pending, in
/// the source's order.
#[must_use]
pub fn pending_startup_services(signals: StartupSignals) -> Vec<&'static str> {
    let mut pending = Vec::new();
    if !signals.friends_loaded {
        pending.push("friend roster baseline");
    }
    if !signals.pipeline_connected {
        pending.push("realtime transport");
    }
    if !signals.favorites_loaded {
        pending.push("favorites hydration");
    }
    pending
}

/// The `detail` line: the joined pending names, empty once nothing is pending.
#[must_use]
pub fn startup_services_detail(signals: StartupSignals) -> String {
    let pending = pending_startup_services(signals);
    join_pending_items(&pending)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attempt_is_current_until_a_newer_one_begins() {
        let mut attempts = AuthAttempts::default();
        assert_eq!(attempts.current(), 0);
        let first = attempts.begin();
        assert_eq!(first, 1);
        assert!(attempts.is_current(first));
        assert!(attempts.ensure_current(first).is_ok());
        let second = attempts.begin();
        assert!(!attempts.is_current(first));
        assert_eq!(attempts.ensure_current(first), Err(AuthAttemptSuperseded));
        assert!(attempts.ensure_current(second).is_ok());
    }

    #[test]
    fn the_chatbox_label_prefers_the_pause_reason_over_the_activity() {
        let paused = ChatboxStatus {
            pause_reason: Some(ChatboxPauseReason::Isolated),
            activity: ChatboxActivity::Afk,
        };
        assert_eq!(
            chatbox_status_label_key(paused),
            Some("view.tools.chatbox.status.isolated")
        );
        for (reason, key) in [
            (ChatboxPauseReason::Disabled, "view.tools.chatbox.status.off"),
            (
                ChatboxPauseReason::GameNotRunning,
                "view.tools.chatbox.status.game_not_running",
            ),
        ] {
            assert_eq!(
                chatbox_status_label_key(ChatboxStatus {
                    pause_reason: Some(reason),
                    activity: ChatboxActivity::Off,
                }),
                Some(key)
            );
        }
        for (activity, key) in [
            (ChatboxActivity::Off, "view.tools.chatbox.status.off"),
            (ChatboxActivity::Status, "view.tools.chatbox.status.showing"),
            (ChatboxActivity::Manual, "view.tools.chatbox.status.manual"),
            (ChatboxActivity::Afk, "view.tools.chatbox.status.afk"),
        ] {
            assert_eq!(
                chatbox_status_label_key(ChatboxStatus {
                    pause_reason: None,
                    activity,
                }),
                Some(key)
            );
        }
    }

    #[test]
    fn the_pending_list_joins_the_way_the_source_writes_it() {
        assert_eq!(join_pending_items(&[]), "");
        assert_eq!(join_pending_items(&["a"]), "a");
        assert_eq!(join_pending_items(&["a", "b"]), "a and b");
        assert_eq!(join_pending_items(&["a", "b", "c"]), "a, b, and c");
        assert_eq!(join_pending_items(&["a", "b", "c", "d"]), "a, b, c, and d");
    }

    #[test]
    fn the_startup_detail_lists_only_what_is_still_pending() {
        let all = StartupSignals::default();
        assert_eq!(pending_startup_services(all).len(), 3);
        assert_eq!(
            startup_services_detail(all),
            "friend roster baseline, realtime transport, and favorites hydration"
        );
        let done = StartupSignals {
            friends_loaded: true,
            pipeline_connected: true,
            favorites_loaded: false,
        };
        assert_eq!(startup_services_detail(done), "favorites hydration");
        let complete = StartupSignals {
            friends_loaded: true,
            pipeline_connected: true,
            favorites_loaded: true,
        };
        assert!(pending_startup_services(complete).is_empty());
        assert_eq!(startup_services_detail(complete), "");
    }
}

