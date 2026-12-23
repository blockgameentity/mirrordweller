//! The feed's time column and column scope, ported from
//! `src/features/feed/feedTimeDisplay.ts` and `feedColumnScope.ts`.
//!
//! The relative column is Intl's `short` style with `minute` as its smallest
//! unit, and its width is measured from six samples so the column never jumps.

use crate::i18n::ago::{self, Unit};

/// `MINUTE_MS`.
pub const MINUTE_MS: i64 = 60_000;

/// `formatFeedRelativeTime`: a short relative time, or `-` for a timestamp that
/// will not parse.
///
/// In the language in use. The style is `Intl.RelativeTimeFormat`'s `short`: `now`, `in 5 min`,
/// `1 hr ago`, `3 days ago`, and so on, with seconds never shown.
#[must_use]
pub fn relative_time(value: Option<&str>, now_ms: i64) -> String {
    let Some(timestamp) = value.and_then(parse_timestamp) else {
        return "-".to_owned();
    };
    let delta = timestamp - now_ms;
    if delta.unsigned_abs() < MINUTE_MS as u64 {
        return ago::now().to_owned();
    }
    // The magnitude is what picks the unit; the sign only picks past or future.
    let minutes = delta.abs() / MINUTE_MS;
    let (amount, unit) = match minutes {
        0..=59 => (minutes, Unit::Minute),
        60..=1_439 => (minutes / 60, Unit::Hour),
        1_440..=43_199 => (minutes / 1_440, Unit::Day),
        43_200..=525_599 => (minutes / 43_200, Unit::Month),
        _ => (minutes / 525_600, Unit::Year),
    };
    ago::relative(amount, unit, delta > 0)
}

/// `dateFromUnknown`: a timestamp the app can parse, as milliseconds.
///
/// Accepts an ISO 8601 string and a bare millisecond or second count, which is
/// what the feed's records carry.
#[must_use]
pub fn parse_timestamp(value: &str) -> Option<i64> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(number) = trimmed.parse::<i64>() {
        // A value this small cannot be milliseconds since 1970.
        return Some(if number.abs() < 100_000_000_000 {
            number * 1000
        } else {
            number
        });
    }
    chrono::DateTime::parse_from_rfc3339(trimmed)
        .ok()
        .map(|parsed| parsed.timestamp_millis())
}

/// `FeedColumnFavoriteGroupSelection`: `all` or a list of group keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupSelection {
    All,
    Groups(Vec<String>),
}

impl GroupSelection {
    /// The keys the selection names, with `all` giving none.
    #[must_use]
    pub fn keys(&self) -> Vec<String> {
        match self {
            Self::All => Vec::new(),
            Self::Groups(keys) => keys
                .iter()
                .map(|key| key.trim().to_owned())
                .filter(|key| !key.is_empty())
                .collect(),
        }
    }

    /// Whether the selection is `all`.
    #[must_use]
    pub fn is_all(&self) -> bool {
        matches!(self, Self::All)
    }
}

/// A remote favourite, as the scope code reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemoteFavorite {
    pub group_key: String,
    pub favorite_id: String,
    pub kind: String,
}

/// `buildFavoriteIdsForGroupSelection`: the friend ids a selection covers.
///
/// Only `friend` favourites count, a remote one matches on its `$groupKey`,
/// and a local one on `local:<groupId>`.
#[must_use]
pub fn favorite_ids_for_selection(
    selection: &GroupSelection,
    local_friend_favorites: &[(String, Vec<String>)],
    remote: &[RemoteFavorite],
) -> Vec<String> {
    let all = selection.is_all();
    let keys = selection.keys();
    let mut ids: Vec<String> = Vec::new();
    let mut push = |id: &str| {
        let id = id.trim().to_owned();
        if !id.is_empty() && !ids.iter().any(|existing| existing == &id) {
            ids.push(id);
        }
    };
    for favorite in remote {
        if favorite.kind != "friend" {
            continue;
        }
        let group = favorite.group_key.trim();
        if !all && !keys.iter().any(|key| key == group) {
            continue;
        }
        push(&favorite.favorite_id);
    }
    for (group_id, members) in local_friend_favorites {
        let key = format!("local:{}", group_id.trim());
        if !all && !keys.iter().any(|selected| selected == &key) {
            continue;
        }
        for member in members {
            push(member);
        }
    }
    ids
}

/// The `friendScope` a feed column carries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FriendScope {
    /// `all` or `favorites`.
    pub kind: String,
    pub group_keys: Option<GroupSelection>,
    pub excluded_favorite_group_keys: Option<GroupSelection>,
}

/// A feed column's config, as the scope code reads it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColumnConfig {
    pub friend_scope: FriendScope,
    pub feed_types: Vec<String>,
}

/// `buildFeedColumnFavoriteIds`: the ids a favourites column includes.
#[must_use]
pub fn column_favorite_ids(
    column: &ColumnConfig,
    local: &[(String, Vec<String>)],
    remote: &[RemoteFavorite],
) -> Vec<String> {
    if column.friend_scope.kind != "favorites" {
        return Vec::new();
    }
    let selection = column
        .friend_scope
        .group_keys
        .clone()
        .unwrap_or(GroupSelection::All);
    favorite_ids_for_selection(&selection, local, remote)
}

/// `buildFeedColumnExcludedFavoriteIds`: the ids the column hides; no
/// exclusion or an empty list excludes nothing.
#[must_use]
pub fn column_excluded_ids(
    column: &ColumnConfig,
    local: &[(String, Vec<String>)],
    remote: &[RemoteFavorite],
) -> Vec<String> {
    let Some(selection) = column.friend_scope.excluded_favorite_group_keys.clone() else {
        return Vec::new();
    };
    if !selection.is_all() && selection.keys().is_empty() {
        return Vec::new();
    }
    favorite_ids_for_selection(&selection, local, remote)
}

#[cfg(test)]
#[path = "feedtime_tests.rs"]
mod tests;
