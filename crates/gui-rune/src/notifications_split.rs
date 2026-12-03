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

    /// The open group lines, in the order they were opened.
    #[must_use]
    pub fn open_keys(&self) -> &[String] {
        &self.open
    }
}

/// The emoji catalog: `name` and `previewFile` for every default emoji.
pub static DEFAULT_EMOJI_CATALOG: [(&str, &str); 40] = [
    ("Angry", "Angry.webp"),
    ("Blushing", "Blush.webp"),
    ("Crying", "Crying.webp"),
    ("Frown", "Frown.webp"),
    ("Hand Wave", "Handwave.webp"),
    ("Hang Ten", "Summer_Hangten.webp"),
    ("In Love", "Inlove.webp"),
    ("Jack O Lantern", "Fall_Jackolantern.webp"),
    ("Kiss", "Kiss.webp"),
    ("Laugh", "Laugh.webp"),
    ("Skull", "Fall_Skull.webp"),
    ("Smile", "Smile.webp"),
    ("Spooky Ghost", "Fall_Ghost.webp"),
    ("Stoic", "Stoic.webp"),
    ("Sunglasses", "Sunglasses.webp"),
    ("Thinking", "Thinking.webp"),
    ("Thumbs Down", "Dislike.webp"),
    ("Thumbs Up", "Like.webp"),
    ("Tongue Out", "Tongue.webp"),
    ("Wow", "Wow.webp"),
    ("Arrow Point", "Accessibility_Arrow.webp"),
    ("Can't see", "Accessibility_Blind.webp"),
    ("Hourglass", "Accessibility_Hourglass.webp"),
    ("Keyboard", "Accessibility_Keyboard.webp"),
    ("No Headphones", "Accessibility_Deafened.webp"),
    ("No Mic", "Accessibility_Muted.webp"),
    ("Portal", "Accessibility_Portal.webp"),
    ("Shush", "Accessibility_Shush.webp"),
    ("Bats", "Fall_Bat.webp"),
    ("Cloud", "Cloud.webp"),
    ("Fire", "Fire.webp"),
    ("Snow Fall", "Winter_Snowflake.webp"),
    ("Snowball", "Snowball_-_emoji_animation_type.gif"),
    ("Stop", "Stop.webp"),
    ("Zzz", "ZZZZ.webp"),
    ("Anger", "Anger.webp"),
    ("Balloon", "Balloon.webp"),
    ("Confetti", "Confetti.webp"),
    ("Ouch", "Ouch.webp"),
    ("Sparkles", "Sparkles.webp"),
];

/// `defaultEmojiId`: `default_` plus the lowercased, underscored name.
#[must_use]
pub fn default_emoji_id(name: &str) -> String {
    format!("default_{}", name.replace(' ', "_").to_lowercase())
}

/// `defaultEmojiName`: the catalog's name, or the id with `default_` stripped
/// and its underscores turned into spaces.
#[must_use]
pub fn default_emoji_name(emoji_id: &str) -> String {
    let key = emoji_id.trim();
    DEFAULT_EMOJI_CATALOG
        .iter()
        .find(|(name, _)| default_emoji_id(name) == key)
        .map_or_else(
            || key.strip_prefix("default_").unwrap_or(key).replace('_', " "),
            |(name, _)| (*name).to_owned(),
        )
}

/// `defaultEmojiPreviewUrl`: the wiki file, or empty for an unknown id.
#[must_use]
pub fn default_emoji_preview_url(emoji_id: &str) -> String {
    let key = emoji_id.trim();
    DEFAULT_EMOJI_CATALOG
        .iter()
        .find(|(name, _)| default_emoji_id(name) == key)
        .map_or_else(String::new, |(_, preview)| {
            format!("https://wiki-files.vrchat.com/{preview}")
        })
}

/// `RECENT_WINDOW_MS`: one day.
pub const RECENT_WINDOW_MS: i64 = 86_400_000;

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

/// `getNotificationLinkScheme`: the text before the first `:`, lowercased.
#[must_use]
pub fn link_scheme(link: &str) -> String {
    let value = link.trim();
    match value.find(':') {
        Some(index) if index > 0 => value[..index].to_lowercase(),
        _ => String::new(),
    }
}

/// `INTERNAL_LINK_SCHEMES`: the schemes that open an entity dialog.
#[must_use]
pub fn link_is_internal(link: &str) -> bool {
    matches!(
        link_scheme(link).as_str(),
        "user" | "group" | "event" | "world" | "avatar"
    )
}

/// The response labels the notification actions show.
pub static RESPONSE_TEXT_KEYS: [(&str, &str); 3] = [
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
/// text itself, else the type, else `Respond`.
#[must_use]
pub fn response_label(text: &str, kind: &str) -> String {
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
    let kind = kind.trim();
    if !kind.is_empty() {
        return kind.to_owned();
    }
    "Respond".to_owned()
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
