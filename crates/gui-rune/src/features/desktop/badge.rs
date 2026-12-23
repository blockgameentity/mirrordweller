//! The unread dot on the tray icon and the Windows taskbar button, while the window
//! is what knows what is unread. In background mode the runtime decides by itself.

use std::cell::Cell;

use super::{mode, window};
use crate::state::State;

thread_local! {
    static SENT: Cell<Option<(bool, bool)>> = const { Cell::new(None) };
}

/// What React counted as unread: invites and notifications, and the friend log.
pub fn unread(count: usize, notified: &[impl AsRef<str>], in_table: bool) -> bool {
    let menu = |key| notified.iter().any(|name| name.as_ref() == key);
    count > 0 || menu("friend-log") || (in_table && menu("notification"))
}

pub fn sync(s: &State) {
    let Some(host) = s.backend.host() else {
        return;
    };
    let notified: Vec<&str> = s.notified_keys.iter().map(String::as_str).collect();
    let active = s.signed_in
        && unread(
            s.notification_unseen,
            &notified,
            host.config_string("notificationLayout", "") == "table",
        );
    let wanted = (
        active && host.config_bool("notificationIconDot", true),
        active && host.config_bool("taskbarIconDot", true),
    );
    if mode::is_background(host) {
        SENT.set(None);
        return;
    }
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
