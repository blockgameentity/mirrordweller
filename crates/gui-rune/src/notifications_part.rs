#[cfg(test)]
use super::*;

/// `BROADCAST_TYPES`: the group announcements and events.
#[must_use]
pub fn is_broadcast_type(kind: &str) -> bool {
    matches!(
        kind,
        "group.announcement" | "group.event.created" | "group.event.starting"
    )
}

/// `GROUP_EVENT_TYPES`: the two templates that carry a banner.
#[must_use]
pub fn is_group_event_type(kind: &str) -> bool {
    matches!(kind, "group.event.created" | "group.event.starting")
}

/// `INVITE_TYPES`.
#[must_use]
pub fn is_invite_view_type(kind: &str) -> bool {
    matches!(
        kind,
        "invite"
            | "requestInvite"
            | "friendRequest"
            | "ignoredFriendRequest"
            | "inviteResponse"
            | "requestInviteResponse"
    )
}

/// `isGroupSender`: a group id sender, an announcement, a group change or any
/// group or moderation type.
#[must_use]
pub fn is_group_sender(sender_user_id: &str, kind: &str) -> bool {
    let group_prefix = sender_user_id.starts_with("grp_");
    group_prefix
        || kind == "event.announcement"
        || kind == "groupChange"
        || kind.starts_with("group.")
        || kind.starts_with("moderation.")
}

/// `boopBody`: a default emoji's legacy suffix is stripped from the message.
#[must_use]
pub fn boop_body(message: &str, default_emoji_id: Option<&str>) -> String {
    let body = message.trim();
    // The server's own "X Booped You! hearts", in English whatever the language: the sender's
    // name, the kind of the notification and the emoji's picture already say it.
    if body.to_lowercase().contains(" booped you") {
        return String::new();
    }
    let Some(emoji_id) = default_emoji_id else {
        return body.to_owned();
    };
    let suffix = format!(" {}", emoji_id.strip_prefix("default_").unwrap_or(emoji_id));
    match body.strip_suffix(&suffix) {
        Some(stripped) => stripped.trim_end().to_owned(),
        None => body.to_owned(),
    }
}

/// `eventResponseGroupId`: the group id a `link` response names.
#[must_use]
pub fn event_response_group_id(responses: &[(String, String)]) -> String {
    for (kind, data) in responses {
        if kind != "link" {
            continue;
        }
        let link = data.trim();
        let Some(rest) = link.strip_prefix("event:") else {
            continue;
        };
        let group_id = rest.split(',').next().unwrap_or("").trim();
        if group_id.starts_with("grp_") {
            return group_id.to_owned();
        }
    }
    String::new()
}

#[cfg(test)]
#[path = "notifications_tests.rs"]
mod tests;
