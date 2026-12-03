//! Game-log session duration aggregation, ported 1:1 from
//! `src/features/game-log/gameLogSessionDurations.ts`.
use serde_json::Value;
use crate::tablelayout::Sort;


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

/// `GAME_LOG_COLUMN_IDS`, in default order.
pub static COLUMN_IDS: [&str; 6] = ["spacer", "created_at", "type", "displayName", "detail", "action"];

/// `DATE_AND_TYPE_SORT_COLUMN_IDS`: the two sortable columns.
pub static SORT_COLUMN_IDS: [&str; 2] = ["created_at", "type"];

/// `STORAGE_KEY`: the table's persisted state.
pub const STORAGE_KEY: &str = "vrcx-0:table:gameLog";

/// `GAME_LOG_DEFAULT_SORTING`: newest first.
#[must_use]
pub fn default_sorting() -> Vec<Sort> {
    vec![Sort {
        id: "created_at".to_owned(),
        desc: true,
    }]
}

/// `sanitizeGameLogSorting`: only the two sortable ids, both fields required,
/// and an empty result falls back to the default.
#[must_use]
pub fn sanitize_sorting(value: &Value) -> Vec<Sort> {
    let Value::Array(items) = value else {
        return default_sorting();
    };
    let filtered: Vec<Sort> = items
        .iter()
        .filter_map(|entry| {
            let id = entry.get("id")?.as_str()?;
            let desc = entry.get("desc")?.as_bool()?;
            if !SORT_COLUMN_IDS.contains(&id) {
                return None;
            }
            Some(Sort {
                id: id.to_owned(),
                desc,
            })
        })
        .collect();
    if filtered.is_empty() {
        default_sorting()
    } else {
        filtered
    }
}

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

/// `sanitizeGameLogColumnOrder`: the stored order with unknowns and duplicates
/// dropped and the missing columns appended, `spacer` always first.
#[must_use]
pub fn sanitize_column_order(value: &Value) -> Vec<String> {
    let Value::Array(items) = value else {
        return COLUMN_IDS.iter().map(|id| (*id).to_owned()).collect();
    };
    let mut ordered: Vec<String> = Vec::new();
    for item in items {
        if let Value::String(column) = item {
            if COLUMN_IDS.contains(&column.as_str()) && !ordered.contains(column) {
                ordered.push(column.clone());
            }
        }
    }
    for column in COLUMN_IDS {
        if !ordered.iter().any(|existing| existing == column) {
            ordered.push(column.to_owned());
        }
    }
    // `spacer` leads, whatever the stored order said.
    let mut next: Vec<String> = vec!["spacer".to_owned()];
    next.extend(ordered.into_iter().filter(|column| column != "spacer"));
    next
}

/// `resolveGameLogPageSize`: an exact size, else the nearest one, with the
/// fallback following the same rule.
#[must_use]
pub fn resolve_page_size(candidate: &Value, page_sizes: &[u32], fallback: Option<u32>) -> u32 {
    let first = page_sizes.first().copied().unwrap_or(DEFAULT_PAGE_SIZES[0]);
    let nearest = |value: u32| -> u32 {
        page_sizes.iter().copied().reduce(|previous, size| {
            if (size as i64 - value as i64).abs() < (previous as i64 - value as i64).abs() {
                size
            } else {
                previous
            }
        }).unwrap_or(first)
    };
    let parsed = match candidate {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse::<i64>().ok(),
        _ => None,
    };
    if let Some(parsed) = parsed {
        if parsed > 0 {
            let parsed = parsed as u32;
            return if page_sizes.contains(&parsed) {
                parsed
            } else {
                nearest(parsed)
            };
        }
    }
    let fallback = fallback.unwrap_or(DEFAULT_PAGE_SIZES[1]);
    if page_sizes.contains(&fallback) {
        fallback
    } else {
        nearest(fallback)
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

/// `getGameLogRowFilterTarget`: what filtering by a row means.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilterTarget {
    pub user_id: String,
    pub user_name: String,
    pub kind: String,
    pub type_label_key: String,
    pub world_id: String,
    pub world_name: String,
}

/// The fields `getGameLogRowFilterTarget` reads from a row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilterRow {
    pub kind: String,
    pub user_id: String,
    pub display_name: String,
    pub world_id: String,
    pub world_name: String,
}

/// `getGameLogRowFilterTarget`: the world only comes with a location or a
/// portal spawn, and a row without a type has no label.
#[must_use]
pub fn row_filter_target(row: &FilterRow) -> FilterTarget {
    let kind = row.kind.trim().to_owned();
    let has_world = kind == "Location" || kind == "PortalSpawn";
    FilterTarget {
        user_id: row.user_id.trim().to_owned(),
        user_name: row.display_name.clone(),
        type_label_key: if kind.is_empty() {
            String::new()
        } else {
            format!("view.game_log.filters.{}", resolve_filter_type(&kind))
        },
        kind,
        world_id: if has_world {
            row.world_id.trim().to_owned()
        } else {
            String::new()
        },
        world_name: if has_world {
            row.world_name.clone()
        } else {
            String::new()
        },
    }
}

/// The row fields the date-and-type sort reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SortableRow {
    pub row_id: i64,
    pub created_at: String,
    pub kind: String,
}

/// `sortTableRowsByDateAndType`: dates compare as timestamps with the row id
/// breaking a tie, types compare as text, and only those two columns sort.
#[must_use]
pub fn sort_rows_by_date_and_type(rows: &[SortableRow], sorting: &[Sort]) -> Vec<SortableRow> {
    let active: Vec<&Sort> = sorting
        .iter()
        .filter(|sort| SORT_COLUMN_IDS.contains(&sort.id.as_str()))
        .collect();
    if active.is_empty() {
        return rows.to_vec();
    }
    let timestamp = |row: &SortableRow| crate::feedtime::parse_timestamp(&row.created_at);
    let compare = |left: &SortableRow, right: &SortableRow, sort: &Sort| -> std::cmp::Ordering {
        let comparison = if sort.id == "created_at" {
            match (timestamp(left), timestamp(right)) {
                (Some(a), Some(b)) if a != b => a.cmp(&b),
                _ => left.row_id.cmp(&right.row_id),
            }
        } else {
            left.kind.cmp(&right.kind)
        };
        if sort.desc {
            comparison.reverse()
        } else {
            comparison
        }
    };
    let mut out = rows.to_vec();
    out.sort_by(|left, right| {
        for sort in &active {
            let comparison = compare(left, right, sort);
            if comparison != std::cmp::Ordering::Equal {
                return comparison;
            }
        }
        std::cmp::Ordering::Equal
    });
    out
}

#[cfg(test)]
#[path = "gamelog_tests.rs"]
mod tests;
