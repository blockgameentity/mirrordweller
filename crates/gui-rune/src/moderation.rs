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

/// `TYPE_LABELS`: the English fallback when no translation answers.
pub static TYPE_LABELS: &[(&str, &str)] = &[
    ("block", "Block"),
    ("unblock", "Unblock"),
    ("mute", "Mute"),
    ("unmute", "Unmute"),
    ("interactOn", "Interact On"),
    ("interactOff", "Interact Off"),
    ("muteChat", "Mute Chat"),
    ("unmuteChat", "Unmute Chat"),
];

/// `MODERATION_COLUMN_IDS`, in table order.
pub static COLUMN_IDS: &[&str] = &[
    "spacer",
    "created",
    "type",
    "sourceDisplayName",
    "targetDisplayName",
    "action",
    "trailing",
];

/// `MODERATION_TYPE_FILTERS_CONFIG_KEY`.
pub const TYPE_FILTERS_CONFIG_KEY: &str = "VRCX_playerModerationTableFilters";
/// `MODERATION_STORAGE_KEY`, built from the data-table prefix.
pub const STORAGE_KEY: &str = "vrcx-0:table:moderation";
/// The data-table prefix the storage key is made of.
pub const DATA_TABLE_PREFIX: &str = "vrcx-0:table:";

/// A `SortingState` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sort {
    pub id: String,
    pub desc: bool,
}

/// `MODERATION_DEFAULT_SORTING`.
#[must_use]
pub fn default_sorting() -> Vec<Sort> {
    vec![Sort {
        id: "created".to_owned(),
        desc: true,
    }]
}

/// The sortable columns: both display-name columns are excluded.
#[must_use]
pub fn sorting_column_ids() -> Vec<&'static str> {
    COLUMN_IDS
        .iter()
        .copied()
        .filter(|id| *id != "sourceDisplayName" && *id != "targetDisplayName")
        .collect()
}

/// `getDataTableStorageKey`.
#[must_use]
pub fn data_table_storage_key(name: &str) -> String {
    format!("{DATA_TABLE_PREFIX}{name}")
}

/// `resolveModerationTypeLabel`: the translation when it differs from the key,
/// else the English label, else the raw type.
#[must_use]
pub fn type_label(moderation_type: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    if moderation_type.is_empty() {
        return String::new();
    }
    let key = format!("view.moderation.filters.{moderation_type}");
    if let Some(label) = lookup(&key) {
        if !label.is_empty() && label != key {
            return label;
        }
    }
    TYPE_LABELS
        .iter()
        .find(|(name, _)| *name == moderation_type)
        .map_or_else(|| moderation_type.to_owned(), |(_, label)| (*label).to_owned())
}

fn is_record(value: &Value) -> bool {
    value.is_object()
}

/// `sanitizeModerationSorting`: only sortable column ids survive; an empty
/// result falls back to the default.
#[must_use]
pub fn sanitize_sorting(value: Option<&Value>) -> Vec<Sort> {
    let Some(entries) = value.and_then(Value::as_array) else {
        return default_sorting();
    };
    let sortable = sorting_column_ids();
    let filtered: Vec<Sort> = entries
        .iter()
        .filter(|entry| is_record(entry))
        .filter_map(|entry| {
            let id = entry.get("id")?.as_str()?;
            if !sortable.contains(&id) {
                return None;
            }
            Some(Sort {
                id: id.to_owned(),
                desc: entry.get("desc").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect();
    if filtered.is_empty() {
        default_sorting()
    } else {
        filtered
    }
}

/// `sanitizeModerationColumnVisibility`: only known columns with boolean values.
#[must_use]
pub fn sanitize_visibility(value: Option<&Value>) -> Vec<(String, bool)> {
    let Some(object) = value.and_then(Value::as_object) else {
        return Vec::new();
    };
    COLUMN_IDS
        .iter()
        .filter_map(|id| {
            object
                .get(*id)
                .and_then(Value::as_bool)
                .map(|visible| ((*id).to_owned(), visible))
        })
        .collect()
}

/// `sanitizeModerationColumnOrder`: known ids first in their stored order, then
/// every missing column in table order.
#[must_use]
pub fn sanitize_column_order(value: Option<&Value>) -> Vec<String> {
    let Some(entries) = value.and_then(Value::as_array) else {
        return COLUMN_IDS.iter().map(|id| (*id).to_owned()).collect();
    };
    let mut ordered: Vec<String> = Vec::new();
    for entry in entries {
        if let Some(column) = entry.as_str() {
            if COLUMN_IDS.contains(&column) && !ordered.iter().any(|existing| existing == column) {
                ordered.push(column.to_owned());
            }
        }
    }
    for column in COLUMN_IDS {
        if !ordered.iter().any(|existing| existing == column) {
            ordered.push((*column).to_owned());
        }
    }
    ordered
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
