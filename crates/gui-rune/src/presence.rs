//! User status and presence, ported 1:1 from `src/shared/utils/friendStatus.ts`,
//! `src/shared/utils/userStatus.ts` and the presence view model in
//! `src/domain/friends/presence.ts`.
//!
//! Everything here is pure: a status string in, a dot class / sort rank / label
//! out. The presence *view* is modelled as data so a friend's place in the
//! roster is decided by the same rules the web build applies.

use serde_json::Value;

use crate::location::{ParsedLocation, parse_location};

/// `FRIEND_STATUSES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Active,
    JoinMe,
    AskMe,
    Busy,
    Offline,
}

impl Status {
    /// Every status, in `FRIEND_STATUSES` order.
    pub const ALL: [Status; 5] = [
        Status::JoinMe,
        Status::Active,
        Status::AskMe,
        Status::Busy,
        Status::Offline,
    ];

    /// The status as the registry spells it.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::JoinMe => "join me",
            Self::AskMe => "ask me",
            Self::Busy => "busy",
            Self::Offline => "offline",
        }
    }

    /// `USER_STATUS_INDICATOR_CLASS_NAMES`.
    #[must_use]
    pub fn indicator_class(self) -> &'static str {
        match self {
            Self::Active => "user-status-indicator online",
            Self::JoinMe => "user-status-indicator joinme",
            Self::AskMe => "user-status-indicator askme",
            Self::Busy => "user-status-indicator busy",
            Self::Offline => "user-status-indicator offline",
        }
    }

    /// `SOLID_USER_STATUS_DOT_CLASS_NAMES`: the indicator plus a filled colour.
    #[must_use]
    pub fn solid_dot_class(self) -> &'static str {
        match self {
            Self::Active => "user-status-indicator online bg-[var(--status-online)]",
            Self::JoinMe => "user-status-indicator joinme bg-[var(--status-joinme)]",
            Self::AskMe => "user-status-indicator askme bg-[var(--status-askme)]",
            Self::Busy => "user-status-indicator busy bg-[var(--status-busy)]",
            Self::Offline => "user-status-indicator offline bg-[var(--status-offline)]",
        }
    }

    /// `userStatusSortRank`: join me, active, ask me, busy, …, offline.
    #[must_use]
    pub fn sort_rank(self) -> u8 {
        match self {
            Self::JoinMe => 0,
            Self::Active => 1,
            Self::AskMe => 2,
            Self::Busy => 3,
            Self::Offline => 5,
        }
    }

    /// `statusLabelKeys`.
    #[must_use]
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Active => "dialog.user.status.online",
            Self::JoinMe => "dialog.user.status.join_me",
            Self::AskMe => "dialog.user.status.ask_me",
            Self::Busy => "dialog.user.status.busy",
            Self::Offline => "dialog.user.status.offline",
        }
    }

    /// `statusLabelFallbacks`.
    #[must_use]
    pub fn label_fallback(self) -> &'static str {
        match self {
            Self::Active => "Online",
            Self::JoinMe => "Join Me",
            Self::AskMe => "Ask Me",
            Self::Busy => "Do Not Disturb",
            Self::Offline => "Offline",
        }
    }
}

/// `normalizeUserStatus`: trims, lowercases, and folds the doubled sentinels.
#[must_use]
pub fn normalize_user_status(value: &str) -> String {
    let status = value.trim().to_lowercase();
    match status.as_str() {
        "joinme" => "join me".to_owned(),
        "askme" => "ask me".to_owned(),
        "offline:offline" => "offline".to_owned(),
        _ if status.starts_with("offline ") => "offline".to_owned(),
        _ => status,
    }
}

/// `userStatusFromValue`: the known status, or `None`.
#[must_use]
pub fn status_from_value(value: &str) -> Option<Status> {
    match normalize_user_status(value).as_str() {
        "join me" => Some(Status::JoinMe),
        "active" => Some(Status::Active),
        "ask me" => Some(Status::AskMe),
        "busy" => Some(Status::Busy),
        "offline" => Some(Status::Offline),
        _ => None,
    }
}

/// `sortStatus`: the comparator the friend list sorts with. Unknown statuses
/// compare equal to everything, as the JS switch falls through to `0`.
#[must_use]
pub fn sort_status(a: &str, b: &str) -> i32 {
    let left = normalize_user_status(a);
    let right = normalize_user_status(b);
    let rank = |s: &str| -> Option<u8> {
        match s {
            "join me" => Some(0),
            "active" => Some(1),
            "ask me" => Some(2),
            "busy" => Some(3),
            "offline" => Some(4),
            _ => None,
        }
    };
    match (rank(&left), rank(&right)) {
        (Some(l), Some(r)) if l != r => {
            if l < r { -1 } else { 1 }
        }
        _ => 0,
    }
}

/// A presence place: where the friend is, and where they are travelling to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub location: ParsedLocation,
    pub traveling_to: Option<ParsedLocation>,
}

/// `PresenceView`.
#[derive(Debug, Clone, PartialEq)]
pub enum View {
    Online {
        place: Place,
        platform: String,
        online_since_ms: Option<i64>,
    },
    PendingOffline {
        place: Place,
        platform: String,
        online_since_ms: Option<i64>,
        target: Target,
        deadline_ms: i64,
    },
    Active {
        platform: String,
    },
    Offline,
}

/// The target of a `pendingOffline` view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Offline,
    Active,
}

/// `FriendRosterBucket`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
    Online,
    Active,
    Offline,
}

impl Bucket {
    /// The bucket's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Active => "active",
            Self::Offline => "offline",
        }
    }
}

impl View {
    /// `presenceSection`.
    #[must_use]
    pub fn section(&self) -> Bucket {
        match self {
            Self::Online { .. } | Self::PendingOffline { .. } => Bucket::Online,
            Self::Active { .. } => Bucket::Active,
            Self::Offline => Bucket::Offline,
        }
    }

    /// `presencePlace`.
    #[must_use]
    pub fn place(&self) -> Option<&Place> {
        match self {
            Self::Online { place, .. } | Self::PendingOffline { place, .. } => Some(place),
            Self::Active { .. } | Self::Offline => None,
        }
    }

    /// `presenceOnlineForMs`.
    #[must_use]
    pub fn online_for_ms(&self, now_ms: i64) -> i64 {
        let since = match self {
            Self::Online { online_since_ms, .. } | Self::PendingOffline { online_since_ms, .. } => {
                *online_since_ms
            }
            Self::Active { .. } | Self::Offline => return 0,
        };
        since.filter(|since| *since <= now_ms).map_or(0, |since| now_ms - since)
    }

    /// `presenceStatusKey`.
    #[must_use]
    pub fn status_key(&self, status: Option<Status>) -> String {
        if matches!(self, Self::Offline | Self::PendingOffline { .. })
            || status == Some(Status::Offline)
            || status.is_none()
        {
            return "offline".to_owned();
        }
        match status {
            Some(Status::JoinMe) => "join me".to_owned(),
            Some(Status::AskMe) => "ask me".to_owned(),
            Some(Status::Busy) => "busy".to_owned(),
            _ if matches!(self, Self::Active { .. }) => "state-active".to_owned(),
            _ => "active".to_owned(),
        }
    }

    /// `presenceLocationTag`.
    #[must_use]
    pub fn location_tag(&self, prefer_traveling: bool, require_instance: bool) -> String {
        let Some(place) = self.place() else {
            return if require_instance { String::new() } else { "offline".to_owned() };
        };
        if place.location.is_private {
            return if require_instance { String::new() } else { "private".to_owned() };
        }
        if place.location.is_traveling {
            if prefer_traveling {
                if let Some(traveling) = &place.traveling_to {
                    if traveling.is_real_instance {
                        return traveling.tag.clone();
                    }
                }
            }
            return if require_instance { String::new() } else { "traveling".to_owned() };
        }
        if !place.location.is_real_instance {
            return String::new();
        }
        if require_instance && (place.location.world_id.is_empty() || place.location.instance_id.is_empty()) {
            return String::new();
        }
        place.location.tag.clone()
    }

    /// `presenceTravelingTag`.
    #[must_use]
    pub fn traveling_tag(&self) -> String {
        match self.place() {
            Some(place)
                if place.location.is_traveling
                    && place.traveling_to.as_ref().is_some_and(|t| t.is_real_instance) =>
            {
                place.traveling_to.as_ref().map(|t| t.tag.clone()).unwrap_or_default()
            }
            _ => String::new(),
        }
    }

    /// `presenceLiveInstanceTag`.
    #[must_use]
    pub fn live_instance_tag(&self, prefer_traveling: bool) -> String {
        match self {
            Self::Online { .. } => self.location_tag(prefer_traveling, true),
            _ => String::new(),
        }
    }

    /// `presenceDotClassName`.
    #[must_use]
    pub fn dot_class(&self, status: Option<Status>) -> String {
        match self {
            Self::Offline | Self::PendingOffline { .. } => Status::Offline.solid_dot_class().to_owned(),
            Self::Active { .. } => {
                let status = status.unwrap_or(Status::Active);
                hollow_status_dot_class(status)
            }
            Self::Online { .. } => match status {
                Some(status) if status != Status::Offline => status.solid_dot_class().to_owned(),
                _ => String::new(),
            },
        }
    }
}

#[path = "presence_part.rs"]
mod part;
pub use part::*;

/// `resolveFeedStatusMeta`: the label the feed's status badge shows and the
/// solid dot class it draws. The four presence statuses have both; anything
/// else shows its normalised text, or `Offline` when it is empty, with no dot.
#[must_use]
pub fn feed_status_meta(status: &str) -> (String, &'static str) {
    match status_from_value(status) {
        Some(Status::Active) => ("Online".to_owned(), Status::Active.solid_dot_class()),
        Some(Status::JoinMe) => ("Join Me".to_owned(), Status::JoinMe.solid_dot_class()),
        Some(Status::AskMe) => ("Ask Me".to_owned(), Status::AskMe.solid_dot_class()),
        // The badge says `Busy`, not the dialog's `Do Not Disturb`.
        Some(Status::Busy) => ("Busy".to_owned(), Status::Busy.solid_dot_class()),
        Some(Status::Offline) => ("Offline".to_owned(), Status::Offline.solid_dot_class()),
        None => {
            let normalized = normalize_user_status(status);
            let label = if normalized.is_empty() {
                "Offline".to_owned()
            } else {
                normalized
            };
            (label, "")
        }
    }
}

/// The label `feed_status_meta` shows, which is what the badge's `title` is.
#[must_use]
pub fn feed_status_label(status: &str) -> String {
    feed_status_meta(status).0
}
