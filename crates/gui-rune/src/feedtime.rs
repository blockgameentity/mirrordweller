//! The feed's time column and column scope, ported from
//! `src/features/feed/feedTimeDisplay.ts` and `feedColumnScope.ts`.
//!
//! The relative column is Intl's `short` style with `minute` as its smallest
//! unit, and its width is measured from six samples so the column never jumps.

use serde_json::Value;

/// `MINUTE_MS`.
pub const MINUTE_MS: i64 = 60_000;
/// `RELATIVE_WIDTH_SAMPLE_OFFSETS_MS`: the ages the column is sized against.
pub static SAMPLE_OFFSETS_MS: [i64; 6] = [
    59 * MINUTE_MS,
    23 * 60 * MINUTE_MS,
    6 * 24 * 60 * MINUTE_MS,
    3 * 7 * 24 * 60 * MINUTE_MS,
    11 * 30 * 24 * 60 * MINUTE_MS,
    99 * 365 * 24 * 60 * MINUTE_MS,
];

/// `formatFeedRelativeTime`: a short relative time, or `-` for a timestamp that
/// will not parse.
///
/// The style is `Intl.RelativeTimeFormat`'s `short`: `now`, `in 5 min`,
/// `1 hr ago`, `3 days ago`, and so on, with seconds never shown.
#[must_use]
pub fn relative_time(value: Option<&str>, now_ms: i64) -> String {
    let Some(timestamp) = value.and_then(parse_timestamp) else {
        return "-".to_owned();
    };
    let delta = timestamp - now_ms;
    if delta.unsigned_abs() < MINUTE_MS as u64 {
        return "now".to_owned();
    }
    // The magnitude is what picks the unit; the sign only picks `ago` or `in`.
    let unit = |millis: i64| -> (i64, &'static str) {
        let minutes = millis.abs() / MINUTE_MS;
        if minutes < 60 {
            (minutes, "min")
        } else if minutes < 60 * 24 {
            (minutes / 60, "hr")
        } else if minutes < 60 * 24 * 30 {
            (minutes / (60 * 24), "days")
        } else if minutes < 60 * 24 * 365 {
            (minutes / (60 * 24 * 30), "mths")
        } else {
            (minutes / (60 * 24 * 365), "yrs")
        }
    };
    let (amount, unit) = unit(delta);
    if amount == 0 {
        // A magnitude under a minute is "now"; the branch above covers it, but
        // a rounding edge can still land here.
        return "now".to_owned();
    }
    if delta < 0 {
        format!("{} {unit} ago", amount.abs())
    } else {
        format!("in {} {unit}", amount.abs())
    }
}

/// `formatFeedExactTime`: the stored timestamp as text, or `-` for nothing.
///
/// The `format` argument is `short` or `long`, but a timestamp that is already
/// text is shown as it came, as `formatDateFilter` does for a plain string.
#[must_use]
pub fn exact_time(value: Option<&str>, long: bool) -> String {
    let Some(value) = value else {
        return "-".to_owned();
    };
    if value.trim().is_empty() {
        return "-".to_owned();
    }
    match parse_timestamp(value) {
        Some(ms) => {
            let _ = long;
            // An ISO timestamp renders as the ISO date, which is what the short
            // filter yields for a machine-readable input.
            format_iso(ms)
        }
        None => value.to_owned(),
    }
}

/// `textWidthInCh`: wide characters count two columns.
#[must_use]
pub fn text_width_in_ch(text: &str) -> usize {
    text.chars()
        .map(|c| if (c as u32) >= 0x2e80 { 2 } else { 1 })
        .sum()
}

/// `getFeedRelativeTimeMinWidth`: the widest sample plus `ch`.
#[must_use]
pub fn relative_time_min_width(now_ms: i64) -> String {
    let mut widest = text_width_in_ch(&relative_time(Some(&format_iso(now_ms)), now_ms));
    for offset in SAMPLE_OFFSETS_MS {
        let sample = relative_time(Some(&format_iso(now_ms - offset)), now_ms);
        widest = widest.max(text_width_in_ch(&sample));
    }
    format!("{widest}ch")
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

fn format_iso(ms: i64) -> String {
    match chrono::DateTime::from_timestamp_millis(ms) {
        Some(parsed) => parsed.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        None => String::new(),
    }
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

/// The labels `describeFeedColumnScope` composes.
#[derive(Debug, Clone)]
pub struct ScopeLabels {
    pub all_favorites: String,
    pub all_friends: String,
    pub excluded_all_favorites: String,
    /// The excluded-group count label, `None` when the caller has none.
    pub excluded_group_count: Option<fn(usize) -> String>,
    pub group_count: fn(usize) -> String,
    pub type_label: fn(&str) -> String,
}

/// `describeFeedColumnScope`: scope, exclusion and the feed types, joined with
/// ` · ` and empty parts dropped.
#[must_use]
pub fn describe_scope(column: &ColumnConfig, labels: &ScopeLabels) -> String {
    let scope = if column.friend_scope.kind == "favorites" {
        match &column.friend_scope.group_keys {
            Some(GroupSelection::All) | None => labels.all_favorites.clone(),
            Some(GroupSelection::Groups(keys)) => (labels.group_count)(keys.len()),
        }
    } else {
        labels.all_friends.clone()
    };
    let exclusion = match &column.friend_scope.excluded_favorite_group_keys {
        Some(GroupSelection::All) => labels.excluded_all_favorites.clone(),
        Some(GroupSelection::Groups(keys)) if !keys.is_empty() => labels
            .excluded_group_count
            .map_or_else(String::new, |label| label(keys.len())),
        _ => String::new(),
    };
    let types = column
        .feed_types
        .iter()
        .map(|kind| (labels.type_label)(kind))
        .collect::<Vec<_>>()
        .join(", ");
    [scope, exclusion, types]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// A feed row's timestamp field, as the table reads it.
#[must_use]
pub fn row_timestamp(row: &Value) -> Option<String> {
    for key in ["created_at", "createdAt", "timestamp"] {
        if let Some(Value::String(text)) = row.get(key) {
            if !text.trim().is_empty() {
                return Some(text.clone());
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "feedtime_tests.rs"]
mod tests;
