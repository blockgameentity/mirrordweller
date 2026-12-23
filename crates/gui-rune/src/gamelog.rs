//! Game-log session duration aggregation, ported 1:1 from
//! `src/features/game-log/gameLogSessionDurations.ts`.
use serde_json::Value;

use std::collections::BTreeMap;

/// One player-duration row, the shape of `GameLogSessionPlayerDurationRowDto`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurationRow {
    pub display_name: String,
    pub user_id: String,
    /// Milliseconds this row contributes.
    pub time: i64,
}

/// A player identity, the shape of `GameLogSessionPlayerIdentity`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub display_name: String,
    pub user_id: String,
}

/// `buildGameLogSessionDurationDetails`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DurationDetails {
    /// Total milliseconds per player key.
    pub duration_by_key: BTreeMap<String, i64>,
    /// The largest total, or `0` when there are none.
    pub max_duration_ms: i64,
}

/// `playerDurationKey`: the user id when there is one, else the uppercased
/// display name, prefixed so the two never collide.
#[must_use]
pub fn player_duration_key(item: Option<&Identity>) -> String {
    let Some(item) = item else {
        return String::new();
    };
    let user_id = item.user_id.trim();
    if !user_id.is_empty() {
        return format!("id:{user_id}");
    }
    let display_name = item.display_name.trim().to_uppercase();
    if display_name.is_empty() {
        String::new()
    } else {
        format!("name:{display_name}")
    }
}

/// Aggregates every positive duration by player.
#[must_use]
pub fn build_duration_details(rows: &[DurationRow]) -> DurationDetails {
    let mut duration_by_key: BTreeMap<String, i64> = BTreeMap::new();
    for row in rows {
        let key = player_duration_key(Some(&Identity {
            display_name: row.display_name.clone(),
            user_id: row.user_id.clone(),
        }));
        if key.is_empty() || row.time <= 0 {
            continue;
        }
        *duration_by_key.entry(key).or_insert(0) += row.time;
    }
    let max_duration_ms = duration_by_key
        .values()
        .copied()
        .max()
        .unwrap_or(0)
        .max(0);
    DurationDetails {
        duration_by_key,
        max_duration_ms,
    }
}

/// `getGameLogSessionPlayerDuration`: zero when the player has no rows.
#[must_use]
pub fn session_player_duration(
    duration_by_key: &BTreeMap<String, i64>,
    item: Option<&Identity>,
) -> i64 {
    let key = player_duration_key(item);
    if key.is_empty() {
        return 0;
    }
    duration_by_key.get(&key).copied().unwrap_or(0)
}

/// `GAME_LOG_SESSION_DATE_RANGE_MAX_DAYS`.
pub const SESSION_DATE_RANGE_MAX_DAYS: i64 = 7;

/// `GAME_LOG_DEFAULT_PAGE_SIZES`.
pub static DEFAULT_PAGE_SIZES: [u32; 6] = [10, 15, 20, 25, 50, 100];

/// `sanitizeGameLogPageSizes`: positive sizes up to a thousand, deduplicated
/// and sorted, else the defaults.
#[must_use]
pub fn sanitize_page_sizes(value: &Value) -> Vec<u32> {
    let Value::Array(items) = value else {
        return DEFAULT_PAGE_SIZES.to_vec();
    };
    let mut sizes: Vec<u32> = Vec::new();
    for item in items {
        let parsed = match item {
            Value::Number(number) => number.as_i64(),
            Value::String(text) => text.trim().parse::<i64>().ok(),
            _ => None,
        };
        let Some(parsed) = parsed else {
            continue;
        };
        if parsed <= 0 || parsed > 1000 {
            continue;
        }
        let parsed = parsed as u32;
        if !sizes.contains(&parsed) {
            sizes.push(parsed);
        }
    }
    sizes.sort_unstable();
    if sizes.is_empty() {
        DEFAULT_PAGE_SIZES.to_vec()
    } else {
        sizes
    }
}

/// `resolveGameLogFilterType`: the `Group` variants report as their player
/// event, so the filter menu shows one label per event.
#[must_use]
pub fn resolve_filter_type(kind: &str) -> &str {
    match kind {
        "JoinGroup" => "OnPlayerJoined",
        "LeftGroup" => "OnPlayerLeft",
        other => other,
    }
}

#[cfg(test)]
#[path = "gamelog_tests.rs"]
mod tests;
