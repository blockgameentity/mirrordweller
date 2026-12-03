use super::*;

/// `shouldShowDeleteLog`: a friend request only shows it once it expired.
#[must_use]
pub fn should_show_delete_log(notification: &SeenLike, now_ms: i64) -> bool {
    if notification.kind == "friendRequest" || notification.kind == "ignoredFriendRequest" {
        return is_expired(notification, now_ms);
    }
    true
}

/// The fields the notification's message and sender helpers read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowFields {
    pub title: String,
    pub body: String,
    pub invite_message: String,
    pub request_message: String,
    pub response_message: String,
    pub world_name: String,
    pub sender_display_name: String,
    pub sender_username: String,
    pub sender_user_icon: String,
    pub image_url: String,
    pub group_name: String,
    pub kind: String,
    pub link: String,
}

/// `getNotificationMessage`: every part of the message, joined with a space.
#[must_use]
pub fn message_text(row: &RowFields, body: &str) -> String {
    [
        row.title.as_str(),
        body,
        row.invite_message.as_str(),
        row.request_message.as_str(),
        row.response_message.as_str(),
        row.world_name.as_str(),
    ]
    .iter()
    .map(|value| value.trim())
    .filter(|value| !value.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

/// `getSenderName`: the first name the record carries.
#[must_use]
pub fn sender_name(row: &RowFields) -> String {
    [
        row.sender_display_name.as_str(),
        row.sender_username.as_str(),
        row.title.as_str(),
        row.group_name.as_str(),
    ]
    .iter()
    .map(|value| value.trim())
    .find(|value| !value.is_empty())
    .unwrap_or("")
    .to_owned()
}

/// `getNotificationImageUrl`: the sender's icon, unless it is a `default_`
/// placeholder.
#[must_use]
pub fn notification_image_url(row: &RowFields) -> String {
    [row.image_url.as_str(), row.sender_user_icon.as_str()]
        .iter()
        .map(|value| value.trim())
        .find(|value| !value.is_empty() && !value.starts_with("default_"))
        .unwrap_or("")
        .to_owned()
}

/// `matchesNotificationSearch`: any of the row's text fields contains the
/// trimmed, lowercased query.
#[must_use]
pub fn matches_search(row: &RowFields, search: &str) -> bool {
    let query = search.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    [
        row.kind.as_str(),
        row.sender_display_name.as_str(),
        row.sender_username.as_str(),
        row.title.as_str(),
        row.body.as_str(),
        row.link.as_str(),
        row.world_name.as_str(),
        row.invite_message.as_str(),
        row.request_message.as_str(),
        row.response_message.as_str(),
        row.group_name.as_str(),
    ]
    .iter()
    .any(|value| value.to_lowercase().contains(&query))
}

/// `filterNotificationRows`: the type filter, then the search.
#[must_use]
pub fn filter_rows<'a>(
    rows: &'a [RowFields],
    filters: &[String],
    search: &str,
) -> Vec<&'a RowFields> {
    rows.iter()
        .filter(|row| {
            filters.is_empty() || filters.iter().any(|kind| kind == &row.kind)
        })
        .filter(|row| matches_search(row, search))
        .collect()
}

/// `normalizeWorldTarget`: the instance tag when the location is a real
/// instance, else the world id, else the text before the first `:`.
#[must_use]
pub fn normalize_world_target(value: &str) -> String {
    let text = value.trim();
    match crate::location::parse_location(text) {
        parsed if parsed.is_real_instance && !parsed.instance_id.is_empty() => {
            parsed.instance_id.clone()
        }
        parsed if !parsed.world_id.is_empty() => parsed.world_id.clone(),
        _ => text.split(':').next().unwrap_or(text).to_owned(),
    }
}

/// A cached group instance, as the notification link helpers read it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CachedInstance {
    pub location: String,
    pub instance_id: String,
    /// The nested `instance` object's location, when one is present.
    pub nested_location: String,
    pub closed_at: Option<String>,
}

/// `getCachedInstanceLocation`: the instance's location, then its id.
#[must_use]
pub fn cached_instance_location(instance: &CachedInstance) -> String {
    [instance.location.as_str(), instance.nested_location.as_str(), instance.instance_id.as_str()]
        .iter()
        .map(|value| value.trim())
        .find(|value| !value.is_empty())
        .unwrap_or("")
        .to_owned()
}

/// `buildCachedInstanceMap`: location to instance, skipping instances with no
/// location.
#[must_use]
pub fn cached_instance_map(instances: &[CachedInstance]) -> Vec<(String, CachedInstance)> {
    let mut out: Vec<(String, CachedInstance)> = Vec::new();
    for instance in instances {
        let location = cached_instance_location(instance);
        if location.is_empty() {
            continue;
        }
        if !out.iter().any(|(known, _)| known == &location) {
            out.push((location, instance.clone()));
        }
    }
    out
}

/// `NOTIFICATION_TYPES`: every type the view model renders with its own
/// template.
pub static KNOWN_TYPES: [&str; 40] = [
    "invite",
    "requestInvite",
    "inviteResponse",
    "requestInviteResponse",
    "friendRequest",
    "ignoredFriendRequest",
    "boop",
    "message",
    "groupChange",
    "group.announcement",
    "group.event.created",
    "group.event.starting",
    "group.invite",
    "group.joinRequest",
    "group.transfer",
    "group.queueReady",
    "event.announcement",
    "moderation.warning",
    "moderation.kick",
    "moderation.ban",
    "instance.closed",
    "instance.queued",
    "invite.instance.contentGated",
    "economy.purchaseUpdate",
    "economy.balanceLow",
    "economy.alert",
    "economy.subscription",
    "economy.contentGated",
    "badge.earned",
    "vrcplus.gift",
    "vrcplus.purchase",
    "vrcplus.subscription",
    "friend.online",
    "friend.offline",
    "friend.location",
    "avatar.change",
    "status.update",
    "notification",
    "announcement",
    "unknown",
];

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

/// `PERSON_TYPES`.
#[must_use]
pub fn is_person_type(kind: &str) -> bool {
    matches!(kind, "boop" | "message")
}

/// The template the view model picks: `fallback` for an unknown type,
/// `broadcast` for a group announcement or event, `compact` otherwise.
#[must_use]
pub fn template_of(kind: &str) -> &'static str {
    if kind.is_empty() || !KNOWN_TYPES.contains(&kind) {
        "fallback"
    } else if is_broadcast_type(kind) {
        "broadcast"
    } else {
        "compact"
    }
}

/// `getNotificationBodyText`: `instance.closed` has no body, a `messageKey`
/// resolves through the translator, else the message is the body.
#[must_use]
pub fn body_text(kind: &str, message_key: Option<&str>, message: &str) -> String {
    if kind == "instance.closed" {
        return String::new();
    }
    match message_key {
        Some(key) if !key.is_empty() => key.to_owned(),
        _ => message.trim().to_owned(),
    }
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

/// `useSessionUnreadKeys`: the ids that became unseen during this session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionUnread {
    keys: Vec<String>,
}

impl SessionUnread {
    /// Adds the unseen rows' ids, keeping what it already had.
    pub fn observe(&mut self, rows: &[(String, SeenLike)], now_ms: i64) {
        for (id, notification) in rows {
            if id.is_empty() || self.keys.iter().any(|key| key == id) {
                continue;
            }
            if is_unseen(notification, now_ms) {
                self.keys.push(id.clone());
            }
        }
    }

    /// `useNotificationNewThisSession`: whether this row arrived unseen.
    #[must_use]
    pub fn is_new(&self, id: &str) -> bool {
        !id.is_empty() && self.keys.iter().any(|key| key == id)
    }

    /// The ids recorded so far.
    #[must_use]
    pub fn keys(&self) -> &[String] {
        &self.keys
    }
}

#[cfg(test)]
#[path = "notifications_tests.rs"]
mod tests;
