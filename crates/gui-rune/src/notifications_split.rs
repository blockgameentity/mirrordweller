#[cfg(test)]
use super::*;

/// `useExpandedNotificationGroups`'s state: which group lines are open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expanded {
    open: Vec<String>,
}

impl Expanded {
    /// Whether the group line is open.
    #[must_use]
    pub fn is_open(&self, run_key: &str) -> bool {
        self.open.iter().any(|key| key == run_key)
    }

    /// Opens or closes a group line.
    pub fn toggle(&mut self, run_key: &str) {
        match self.open.iter().position(|key| key == run_key) {
            Some(position) => {
                self.open.remove(position);
            }
            None => self.open.push(run_key.to_owned()),
        }
    }

}

/// The fields `isNotificationExpired` and `isUnseenNotification` read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeenLike {
    pub is_expired: Option<bool>,
    pub expired: Option<bool>,
    pub expires_at: Option<String>,
    /// `version`, defaulting to one.
    pub version: Option<u32>,
    pub kind: String,
    pub seen: Option<bool>,
}

/// `isNotificationExpired`: `$isExpired` wins, then `expired`, then the
/// `expiresAt` compared against `now_ms`.
#[must_use]
pub fn is_expired(notification: &SeenLike, now_ms: i64) -> bool {
    if let Some(value) = notification.is_expired {
        return value;
    }
    if let Some(value) = notification.expired {
        return value;
    }
    let Some(expires_at) = notification.expires_at.as_deref() else {
        return false;
    };
    crate::feedtime::parse_timestamp(expires_at).is_some_and(|ms| ms <= now_ms)
}

/// `isUnseenNotification`: only a version-2 (or an action-required version-1)
/// notification that has been seen false and not expired counts.
#[must_use]
pub fn is_unseen(notification: &SeenLike, now_ms: i64) -> bool {
    let version = notification.version.unwrap_or(1);
    let action_required_v1 = version != 2 && notification.kind == "friendRequest";
    (version == 2 || action_required_v1)
        && notification.seen == Some(false)
        && !is_expired(notification, now_ms)
}

/// `NOTIFICATION_TYPE_LABEL_KEY_OVERRIDES`: the one type whose key differs.
pub fn type_label_key(kind: &str) -> String {
    let mapped = match kind {
        "invite.instance.contentGated" => "inviteInstanceContentGated",
        other => other,
    };
    format!("view.notification.filters.{mapped}")
}

/// The response labels the notification actions show.
pub static RESPONSE_TEXT_KEYS: [(&str, &str); 6] = [
    ("accept", "view.notification.actions.accept"),
    ("decline", "view.notification.actions.decline"),
    ("ignore", "view.notification.actions.ignore"),
    (
        "acknowledge and dismiss this notification",
        "view.notification.responses.acknowledge_and_dismiss",
    ),
    (
        "unsubscribe from this group's announcements",
        "view.notification.responses.unsubscribe_announcements",
    ),
    (
        "unsubscribe from this group's event announcements",
        "view.notification.responses.unsubscribe_announcements",
    ),
];

/// `getResponseLabel`: the translated key for a known response text, else the
/// text itself, else the type, else `Respond`. A response without a text is
/// looked up by its type.
#[must_use]
pub fn response_label(text: &str, kind: &str) -> String {
    let text = if text.trim().is_empty() { kind } else { text };
    let normalized = text.trim().replace('\u{2019}', "'").to_lowercase();
    if let Some((_, key)) = RESPONSE_TEXT_KEYS
        .iter()
        .find(|(value, _)| *value == normalized)
    {
        return (*key).to_owned();
    }
    let text = text.trim();
    if !text.is_empty() {
        return text.to_owned();
    }
    "Respond".to_owned()
}

/// Whether somebody waits for an answer, so that turning it down is one. Anything
/// else is only put away.
#[must_use]
pub fn awaits_answer(kind: &str) -> bool {
    matches!(kind.trim(), "friendRequest" | "invite" | "requestInvite" | "votetokick")
}

/// `canDeclineNotification`: the types that never offer a decline.
#[must_use]
pub fn can_decline(kind: &str, link: &str) -> bool {
    let kind = kind.trim();
    if matches!(
        kind,
        "requestInviteResponse" | "inviteResponse" | "message" | "boop" | "groupChange"
    ) {
        return false;
    }
    if kind.contains("group.")
        || kind.contains("moderation.")
        || kind.contains("instance.")
    {
        return false;
    }
    !link.starts_with("economy.")
}

#[path = "notifications_part.rs"]
mod part;
pub use part::*;
