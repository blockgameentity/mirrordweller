use super::*;

/// A moderation record plus the row the table formats it from.
#[derive(Debug, Clone, PartialEq, Eq)]pub struct ModerationEntry {
    pub row: crate::moderation::Row,
}

/// A plain three-column row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EntryRow {
    pub primary: String,
    pub secondary: String,
    pub meta: String,
    /// The `FeedFilterType` the record carries, which the column view filters on.
    pub kind: String,
}

/// A friend, as the friends list draws it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FriendRow {
    pub id: String,
    pub display_name: String,
    pub status: String,
    pub location: String,
    pub platform: String,
}

/// A game-log session row; `minutes` feeds the duration aggregation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionRow {
    pub primary: String,
    pub secondary: String,
    pub meta: String,
    pub minutes: i64,
}

/// A favorite entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FavoriteRow {
    pub id: String,
    pub title: String,
    pub kind: crate::favorites::Kind,
    pub order_index: Option<i64>,
    pub custom_index: Option<i64>,
    pub player_count: Option<i64>,
    /// The favorite group the row belongs to, for the page's group rail.
    pub group: String,
    /// The tags the tag-mode search reads.
    pub tags: Vec<String>,
    /// The detail line under the title: a world's author, a friend's status.
    pub detail: String,
    /// The entity could not be resolved, so the card shows the unavailable note.
    pub unavailable: bool,
}

/// A group entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GroupRow {
    pub id: String,
    pub display_name: String,
    pub members: u64,
}

/// A notification entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NotificationRow {
    pub title: String,
    pub kind: String,
    pub at: String,
    pub unseen: bool,
}

/// An avatar entry.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvatarRow {
    pub id: String,
    pub name: String,
    pub current: bool,
    pub unity_packages: Option<serde_json::Value>,
}

#[path = "state_part.rs"]
mod part;
pub use part::*;
