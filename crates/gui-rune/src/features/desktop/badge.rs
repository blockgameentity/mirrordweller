//! The unread dot on the tray icon and the Windows taskbar button, while the window
//! is what knows what is unread. In background mode the runtime decides by itself.

use std::cell::Cell;

use super::{mode, window};
use crate::state::State;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Fingerprint {
    config_gen: u64,
    signed_in: bool,
    unseen: usize,
    friend_log: bool,
    notification: bool,
    background: bool,
}

thread_local! {
    static SENT: Cell<Option<(bool, bool)>> = const { Cell::new(None) };
    static LAST: Cell<Option<Fingerprint>> = const { Cell::new(None) };
}

/// What React counted as unread: invites and notifications, and the friend log.
#[cfg(test)]
pub fn unread(count: usize, notified: &[impl AsRef<str>], in_table: bool) -> bool {
    let menu = |key| notified.iter().any(|name| name.as_ref() == key);
    count > 0 || menu("friend-log") || (in_table && menu("notification"))
}

pub fn sync(s: &State) {
    let Some(host) = s.backend.host() else {
        return;
    };
    let background = mode::is_background(host);
    let friend_log = s.notified_keys.iter().any(|k| k == "friend-log");
    let notification = s.notified_keys.iter().any(|k| k == "notification");
    let fp = Fingerprint {
        config_gen: host.local_data().database().config_generation(),
        signed_in: s.signed_in,
        unseen: s.notification_unseen,
        friend_log,
        notification,
        background,
    };
    if LAST.get() == Some(fp) {
        return;
    }
    LAST.set(Some(fp));
    if background {
        SENT.set(None);
        return;
    }
    let active = s.signed_in
        && (s.notification_unseen > 0
            || friend_log
            || (notification && host.config_string("notificationLayout", "") == "table"));
    let wanted = (
        active && host.config_bool("notificationIconDot", true),
        active && host.config_bool("taskbarIconDot", true),
    );
    if SENT.replace(Some(wanted)) != Some(wanted) {
        host.set_frontend_tray_notification(wanted.0);
        window::set_badge(wanted.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_what_react_counted() {
        let none: [&str; 0] = [];
        assert!(!unread(0, &none, false));
        assert!(unread(1, &none, false));
        assert!(unread(0, &["friend-log"], false));
        assert!(!unread(0, &["notification"], false));
        assert!(unread(0, &["notification"], true));
    }
}
