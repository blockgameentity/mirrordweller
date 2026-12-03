//! Loading the shell's state from the Fjall store.
//!
//! Every page draws from [`crate::State`]; this module is the one place that
//! fills it from the database, so the GUI reads the same records the web build
//! wrote. Each partition holds one JSON object per record under its own id.

use serde_json::Value;
use vrcx_0_store_fjall::{FjallStore, Partition};

use crate::state::{
    AvatarRow, EntryRow, FavoriteRow, FriendRow, GroupRow, ModerationEntry, NotificationRow,
    SessionRow, State, ThemeRow,
};

/// The error a hydrate step can fail with.
pub type Result<T> = std::result::Result<T, vrcx_0_store_fjall::StoreError>;

/// Reads one partition, in key order.
///
/// A database that fails to open is not fatal to the shell: the caller keeps
/// whatever it had, and the page shows its empty state.
#[must_use]
pub fn partition_records(store: &FjallStore, partition: Partition) -> Vec<Value> {
    store
        .iter_prefix(partition, "")
        .map(|entries| entries.into_iter().map(|(_, value)| value).collect())
        .unwrap_or_default()
}

fn text(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn number(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(Value::as_i64)
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// A friend record as the panel and the friends page draw it.
#[must_use]
pub fn friend_row(value: &Value) -> FriendRow {
    FriendRow {
        id: text(value, "id"),
        display_name: {
            let name = text(value, "displayName");
            if name.is_empty() {
                text(value, "username")
            } else {
                name
            }
        },
        status: text(value, "status"),
        location: text(value, "location"),
        platform: text(value, "platform"),
    }
}

/// A feed record as the feed table draws it.
#[must_use]
pub fn feed_row(value: &Value) -> EntryRow {
    EntryRow {
        // `type` is the `FeedFilterType` the column view filters on.
        kind: text(value, "type"),
        primary: {
            let name = text(value, "displayName");
            if name.is_empty() {
                text(value, "userId")
            } else {
                name
            }
        },
        secondary: text(value, "type"),
        meta: {
            let created = text(value, "created_at");
            if created.is_empty() {
                text(value, "createdAt")
            } else {
                created
            }
        },
    }
}

/// A game-log record as the session table draws it; `time` is milliseconds.
#[must_use]
pub fn game_log_row(value: &Value) -> SessionRow {
    SessionRow {
        primary: {
            let name = text(value, "displayName");
            if name.is_empty() {
                text(value, "userId")
            } else {
                name
            }
        },
        secondary: text(value, "worldId"),
        meta: text(value, "location"),
        minutes: number(value, "time").unwrap_or(0) / 60_000,
    }
}

/// A favourite record: its kind decides which page lists it.
#[must_use]
pub fn favorite_row(value: &Value) -> FavoriteRow {
    let kind = match text(value, "type").as_str() {
        "world" | "vrcPlusWorld" => crate::favorites::Kind::World,
        "avatar" => crate::favorites::Kind::Avatar,
        _ => crate::favorites::Kind::Friend,
    };
    FavoriteRow {
        id: text(value, "id"),
        title: text(value, "displayName"),
        kind,
        order_index: number(value, "orderIndex"),
        custom_index: number(value, "customIndex"),
        player_count: number(value, "playerCount"),
        group: text(value, "groupName"),
        tags: value
            .get("tags")
            .and_then(Value::as_array)
            .map(|tags| {
                tags.iter()
                    .filter_map(|tag| tag.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
        detail: {
            let author = text(value, "authorName");
            if author.is_empty() {
                text(value, "description")
            } else {
                author
            }
        },
        unavailable: flag(value, "unavailable"),
    }
}

/// A notification record as the notification page buckets it.
#[must_use]
pub fn notification_row(value: &Value) -> NotificationRow {
    let at = {
        let created = text(value, "created_at");
        if created.is_empty() {
            text(value, "createdAt")
        } else {
            created
        }
    };
    NotificationRow {
        title: {
            let message = text(value, "message");
            if message.is_empty() {
                text(value, "type")
            } else {
                message
            }
        },
        kind: text(value, "type"),
        at,
        unseen: !flag(value, "seen"),
    }
}

/// A group record as the groups page draws it.
#[must_use]
pub fn group_row(value: &Value) -> GroupRow {
    GroupRow {
        id: text(value, "id"),
        display_name: text(value, "name"),
        members: number(value, "memberCount").unwrap_or(0).max(0) as u64,
    }
}

/// An avatar record as the avatars page draws it.
#[must_use]
pub fn avatar_row(value: &Value) -> AvatarRow {
    AvatarRow {
        id: text(value, "id"),
        name: text(value, "name"),
        current: flag(value, "current"),
        unity_packages: value.get("unityPackages").cloned(),
    }
}

/// A moderation record as the moderation table draws it.
#[must_use]
pub fn moderation_entry(value: &Value) -> ModerationEntry {
    ModerationEntry {
        row: crate::moderation::Row {
            id: text(value, "id"),
            moderation_type: {
                let kind = text(value, "type");
                if kind.is_empty() {
                    text(value, "moderationType")
                } else {
                    kind
                }
            },
            source_display_name: text(value, "sourceDisplayName"),
            target_display_name: text(value, "targetDisplayName"),
            source_user_id: text(value, "sourceUserId"),
            target_user_id: text(value, "targetUserId"),
            created: {
                let created = text(value, "created_at");
                if created.is_empty() {
                    text(value, "createdAt")
                } else {
                    created
                }
            },
        },
    }
}

/// A community theme record.
#[must_use]
pub fn theme_row(value: &Value) -> ThemeRow {
    ThemeRow {
        id: text(value, "id"),
        name: text(value, "name"),
        author: text(value, "author"),
        color: text(value, "color"),
    }
}

/// Loads every page's data from `store` into `state`.
///
/// The partitions are read in the fixed [`vrcx_0_store_fjall::PARTITIONS`]
/// order; a partition that fails to read is skipped rather than clearing what
/// the shell already had.
pub fn hydrate(state: &mut State, store: &FjallStore) {
    let friends = partition_records(store, Partition::Friends);
    if !friends.is_empty() {
        state.friends = friends.iter().map(friend_row).collect();
    }
    let feed = partition_records(store, Partition::Feed);
    if !feed.is_empty() {
        state.feed_rows = feed.iter().map(feed_row).collect();
    }
    let game_log = partition_records(store, Partition::GameLog);
    if !game_log.is_empty() {
        let rows: Vec<SessionRow> = game_log.iter().map(game_log_row).collect();
        state.instance_rows = rows
            .iter()
            .map(|row| EntryRow {
                kind: String::new(),
                primary: row.primary.clone(),
                secondary: row.secondary.clone(),
                meta: row.meta.clone(),
            })
            .collect();
        state.game_log_rows = rows;
    }
    let favorites = partition_records(store, Partition::Favorites);
    if !favorites.is_empty() {
        state.favorite_rows = favorites.iter().map(favorite_row).collect();
    }
    let notifications = partition_records(store, Partition::Notifications);
    if !notifications.is_empty() {
        state.notification_rows = notifications.iter().map(notification_row).collect();
    }
    let groups = partition_records(store, Partition::Worlds);
    if !groups.is_empty() {
        state.group_rows = groups.iter().map(group_row).collect();
    }
    let avatars = partition_records(store, Partition::Avatars);
    if !avatars.is_empty() {
        state.avatar_rows = avatars.iter().map(avatar_row).collect();
    }
    let moderation = partition_records(store, Partition::Moderation);
    if !moderation.is_empty() {
        state.moderation_rows = moderation.iter().map(moderation_entry).collect();
    }
    let memos = partition_records(store, Partition::Memos);
    if !memos.is_empty() {
        state.community_themes = memos
            .iter()
            .filter(|value| text(value, "kind") == "theme")
            .map(theme_row)
            .collect();
    }
}

/// Where the shell keeps its database.
///
/// `VRCX_0_DB_PATH` wins, then the platform's data directory:
/// `XDG_DATA_HOME` or `~/.local/share` on Linux, `~/Library/Application Support`
/// on macOS and `%APPDATA%` on Windows.
#[must_use]
pub fn store_path() -> std::path::PathBuf {
    if let Ok(path) = std::env::var("VRCX_0_DB_PATH") {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            return std::path::PathBuf::from(trimmed).join("vrcx-0");
        }
    }
    let env = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
    let home = env("HOME").or_else(|| env("USERPROFILE")).unwrap_or_else(|| ".".to_owned());
    if cfg!(target_os = "windows") {
        let base = env("APPDATA").unwrap_or_else(|| format!("{home}\\AppData\\Roaming"));
        return std::path::PathBuf::from(base).join("VRCX-0").join("vrcx-0");
    }
    if cfg!(target_os = "macos") {
        return std::path::PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("VRCX-0")
            .join("vrcx-0");
    }
    let base = env("XDG_DATA_HOME").unwrap_or_else(|| format!("{home}/.local/share"));
    std::path::PathBuf::from(base).join("VRCX-0").join("vrcx-0")
}

/// Opens the shell's database and loads every page from it.
///
/// A database that will not open is not fatal: the shell starts on its empty
/// state, exactly as a first run does.
#[must_use]
pub fn load() -> State {
    let mut state = State::default();
    let path = store_path();
    if let Ok(store) = FjallStore::open(&path) {
        hydrate(&mut state, &store);
    }
    state
}

#[cfg(test)]
#[path = "hydrate_tests.rs"]
mod tests;
