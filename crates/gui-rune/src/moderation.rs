//! Moderation table state, ported 1:1 from
//! `src/features/moderation/moderationPageState.ts` and
//! `src/shared/constants/moderation.ts`.

use serde_json::Value;

/// `moderationTypes`, in declaration order.
pub static TYPES: &[&str] = &[
    "block",
    "unblock",
    "mute",
    "unmute",
    "interactOn",
    "interactOff",
    "muteChat",
    "unmuteChat",
];

/// A `SortingState` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sort {
    pub id: String,
    pub desc: bool,
}

/// `normalizeModerationSelectedTypes`: known types only.
#[must_use]
pub fn normalize_selected_types(value: Option<&Value>) -> Vec<String> {
    let Some(entries) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(Value::as_str)
        .filter(|entry| TYPES.contains(entry))
        .map(str::to_owned)
        .collect()
}

/// `parseModerationSelectedTypes`: the stored value is JSON text.
#[must_use]
pub fn parse_selected_types(value: Option<&str>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    match serde_json::from_str::<Value>(value) {
        Ok(parsed) => normalize_selected_types(Some(&parsed)),
        Err(_) => Vec::new(),
    }
}

/// The row fields the search and key read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Row {
    pub id: String,
    pub moderation_type: String,
    pub source_display_name: String,
    pub target_display_name: String,
    pub source_user_id: String,
    pub target_user_id: String,
    pub created: String,
}

/// `matchesModerationSearch`: name containment, case-insensitive.
#[must_use]
pub fn matches_search(row: &Row, search_query: &str) -> bool {
    if search_query.is_empty() {
        return true;
    }
    let query = search_query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    row.source_display_name.to_lowercase().contains(&query)
        || row.target_display_name.to_lowercase().contains(&query)
}

/// `getModerationRowKey`.
#[must_use]
pub fn row_key(row: &Row) -> String {
    if !row.id.is_empty() {
        return format!("{}:{}", row.id, row.moderation_type);
    }
    format!(
        "{}:{}:{}:{}",
        row.moderation_type, row.source_user_id, row.target_user_id, row.created
    )
}

/// Whether a row passes the type filter; an empty filter shows every type.
#[must_use]
pub fn matches_type(row: &Row, selected: &[String]) -> bool {
    selected.is_empty() || selected.iter().any(|kind| kind == &row.moderation_type)
}

/// The rows the table draws: the type filter, then the search, in the page's
/// sort order, with the row key breaking a true tie so the table never
/// shuffles between frames.
#[must_use]
pub fn visible_rows<'a>(
    rows: &'a [Row],
    selected_types: &[String],
    search_query: &str,
    sorting: &[Sort],
) -> Vec<&'a Row> {
    let mut out: Vec<&Row> = rows
        .iter()
        .filter(|row| matches_type(row, selected_types))
        .filter(|row| matches_search(row, search_query))
        .collect();
    out.sort_by(|left, right| {
        for sort in sorting.iter().rev() {
            let ordering = match sort.id.as_str() {
                "created" => left.created.cmp(&right.created),
                "type" | "action" => left.moderation_type.cmp(&right.moderation_type),
                _ => std::cmp::Ordering::Equal,
            };
            let ordering = if sort.desc { ordering.reverse() } else { ordering };
            if ordering != std::cmp::Ordering::Equal {
                return ordering;
            }
        }
        row_key(left).cmp(&row_key(right))
    });
    out
}

#[cfg(test)]
#[path = "moderation_tests.rs"]
mod tests;
