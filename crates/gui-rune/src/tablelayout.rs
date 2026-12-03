//! Table column layout, row sorting and persisted table state, ported 1:1 from
//! `src/components/data-table/{sortRowsByDateAndType,tableColumnLayout,dataTablePersistence}.ts`.
//!
//! The React column objects are modelled as [`Column`]: the handful of fields
//! the layout helpers read.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

/// `DATE_AND_TYPE_SORT_COLUMN_IDS`.
pub static DATE_AND_TYPE_SORT_COLUMN_IDS: &[&str] = &["created_at", "type"];

/// `COLUMN_SIZING_SAVE_DELAY_MS`.
pub const COLUMN_SIZING_SAVE_DELAY_MS: u64 = 300;

/// One sort instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sort {
    pub id: String,
    pub desc: bool,
}

/// A sortable row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortRow {
    pub row_id: i64,
    pub created_at: String,
    pub kind: String,
}

fn compare_row_dates(left: &SortRow, right: &SortRow) -> i64 {
    let left_ts = crate::iso::parse_millis(&left.created_at);
    let right_ts = crate::iso::parse_millis(&right.created_at);
    if let (Some(left_ts), Some(right_ts)) = (left_ts, right_ts) {
        if left_ts != right_ts {
            return left_ts - right_ts;
        }
    }
    left.row_id - right.row_id
}

/// `sortTableRowsByDateAndType`: only the two known columns participate; an
/// unknown sort column compares equal.
#[must_use]
pub fn sort_rows_by_date_and_type(rows: &[SortRow], sorting: &[Sort]) -> Vec<SortRow> {
    let active: Vec<&Sort> = sorting
        .iter()
        .filter(|sort| DATE_AND_TYPE_SORT_COLUMN_IDS.contains(&sort.id.as_str()))
        .collect();
    if active.is_empty() {
        return rows.to_vec();
    }
    let mut out = rows.to_vec();
    out.sort_by(|left, right| {
        for sort in &active {
            let comparison = if sort.id == "created_at" {
                compare_row_dates(left, right)
            } else if left.kind != right.kind {
                if left.kind > right.kind { 1 } else { -1 }
            } else {
                0
            };
            if comparison != 0 {
                let value = if sort.desc { -comparison } else { comparison };
                return value.cmp(&0);
            }
        }
        std::cmp::Ordering::Equal
    });
    out
}

/// The column fields the layout helpers read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Column {
    pub id: String,
    /// `columnDef.meta.label`, already resolved from a function when needed.
    pub meta_label: Option<String>,
    /// `columnDef.header` when it is a plain string.
    pub header: Option<String>,
    pub is_spacer_meta: bool,
    pub stretch: bool,
    pub has_max_size: bool,
    pub resizing_disabled: bool,
    /// `getCanHide()`, which TanStack derives from `enableHiding`.
    pub can_hide: bool,
    pub visibility_toggle_disabled: bool,
    pub reorder_disabled: bool,
}

impl Column {
    /// `isSpacerColumn`.
    fn is_spacer(&self) -> bool {
        self.id == "__spacer" || self.is_spacer_meta
    }

    /// `hasExplicitColumnLayoutLabel`.
    fn has_explicit_label(&self) -> bool {
        self.meta_label.as_deref().is_some_and(|label| !label.trim().is_empty())
    }
}

/// `resolveColumnLabel`: the meta label, then a string header, then the id.
#[must_use]
pub fn resolve_column_label(column: Option<&Column>) -> String {
    let Some(column) = column else {
        return String::new();
    };
    if let Some(label) = column.meta_label.as_deref() {
        // A function label has already been resolved by the caller; an empty
        // one falls through, exactly as the `typeof === 'string'` check does.
        if !label.trim().is_empty() {
            return label.to_owned();
        }
    }
    if let Some(header) = column.header.as_deref() {
        if !header.trim().is_empty() {
            return header.to_owned();
        }
    }
    column.id.clone()
}

/// `getStretchColumnId`: an explicitly marked column, else the last resizable,
/// unbounded, non-spacer column.
#[must_use]
pub fn stretch_column_id(visible_leaf_columns: &[Column]) -> Option<String> {
    if let Some(marked) = visible_leaf_columns.iter().find(|column| column.stretch) {
        return Some(marked.id.clone());
    }
    for column in visible_leaf_columns.iter().rev() {
        if column.is_spacer() {
            continue;
        }
        if column.has_max_size {
            continue;
        }
        if column.resizing_disabled {
            continue;
        }
        return Some(column.id.clone());
    }
    None
}

/// `getColumnOrder`: the stored order filtered to live columns, then the rest.
#[must_use]
pub fn column_order(stored: &[String], leaf_columns: &[Column]) -> Vec<String> {
    let leaf_ids: Vec<&str> = leaf_columns.iter().map(|column| column.id.as_str()).collect();
    let leaf_set: BTreeSet<&str> = leaf_ids.iter().copied().collect();
    let mut ordered: Vec<String> = stored
        .iter()
        .filter(|id| leaf_set.contains(id.as_str()))
        .cloned()
        .collect();
    let mut seen: BTreeSet<String> = ordered.iter().cloned().collect();
    for id in leaf_ids {
        if seen.insert(id.to_owned()) {
            ordered.push(id.to_owned());
        }
    }
    ordered
}

/// `isColumnToggleable`.
#[must_use]
pub fn is_column_toggleable(column: Option<&Column>) -> bool {
    let Some(column) = column else {
        return false;
    };
    column.can_hide
        && !column.is_spacer()
        && !column.visibility_toggle_disabled
        && column.has_explicit_label()
}

/// `getToggleableColumns`.
#[must_use]
pub fn toggleable_columns(columns: &[Column]) -> Vec<&Column> {
    columns
        .iter()
        .filter(|column| is_column_toggleable(Some(column)))
        .collect()
}

/// `isColumnReorderable`.
#[must_use]
pub fn is_column_reorderable(column: Option<&Column>) -> bool {
    let Some(column) = column else {
        return false;
    };
    !column.is_spacer() && !column.reorder_disabled && column.has_explicit_label()
}

/// `getReorderableColumnIds`.
#[must_use]
pub fn reorderable_column_ids(columns: &[Column]) -> Vec<String> {
    columns
        .iter()
        .filter(|column| is_column_reorderable(Some(column)))
        .map(|column| column.id.clone())
        .collect()
}

/// `moveColumnTo`: the new order, or `None` when the move is a no-op.
#[must_use]
pub fn move_column_to(order: &[String], column_id: &str, target_column_id: &str) -> Option<Vec<String>> {
    if column_id.is_empty() || target_column_id.is_empty() || column_id == target_column_id {
        return None;
    }
    let from_index = order.iter().position(|id| id == column_id)?;
    let to_index = order.iter().position(|id| id == target_column_id)?;
    let mut next = order.to_vec();
    let moved = next.remove(from_index);
    next.insert(to_index, moved);
    Some(next)
}

/// `getAdjacentReorderableColumnId`.
#[must_use]
pub fn adjacent_reorderable_column_id(
    visible_leaf_columns: &[Column],
    column_id: &str,
    direction: i32,
) -> Option<String> {
    let reorderable = reorderable_column_ids(visible_leaf_columns);
    let index = reorderable.iter().position(|id| id == column_id)?;
    let target = index as i64 + i64::from(direction);
    if target < 0 || target as usize >= reorderable.len() {
        return None;
    }
    Some(reorderable[target as usize].clone())
}

/// `getDataTableStorageKey`.
#[must_use]
pub fn data_table_storage_key(table_id: &str) -> String {
    format!("{}{table_id}", crate::storage::storage_key("dataTablePrefix").unwrap_or("vrcx-0:table:"))
}

/// `sanitizeTableColumnSizing`: positive integers only.
#[must_use]
pub fn sanitize_column_sizing(value: Option<&Value>, column_ids: &[String]) -> Vec<(String, i64)> {
    let Some(object) = value.filter(|value| value.is_object()).and_then(Value::as_object) else {
        return Vec::new();
    };
    column_ids
        .iter()
        .filter_map(|id| {
            let text = object
                .get(id)
                .map(|value| match value {
                    Value::String(text) => text.clone(),
                    Value::Null => String::new(),
                    other => other.to_string(),
                })
                .unwrap_or_default();
            let width = parse_int_prefix(&text)?;
            (width > 0).then(|| (id.clone(), width))
        })
        .collect()
}

/// `Number.parseInt(value, 10)`: the leading signed digits, or `None`.
fn parse_int_prefix(value: &str) -> Option<i64> {
    let trimmed = value.trim_start();
    let mut end = 0;
    let bytes = trimmed.as_bytes();
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        end = 1;
    }
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == 0 || (end == 1 && matches!(bytes.first(), Some(b'+' | b'-'))) {
        return None;
    }
    trimmed[..end].parse().ok()
}

/// `sanitizeTableColumnVisibility`: booleans only.
#[must_use]
pub fn sanitize_column_visibility(value: Option<&Value>, column_ids: &[String]) -> Vec<(String, bool)> {
    let Some(object) = value.filter(|value| value.is_object()).and_then(Value::as_object) else {
        return Vec::new();
    };
    column_ids
        .iter()
        .filter_map(|id| {
            object
                .get(id)
                .and_then(Value::as_bool)
                .map(|visible| (id.clone(), visible))
        })
        .collect()
}

/// `sanitizeTableColumnOrder`: known string ids, in stored order.
#[must_use]
pub fn sanitize_column_order(value: Option<&Value>, column_ids: &[String], fallback: &[String]) -> Vec<String> {
    let Some(entries) = value.and_then(Value::as_array) else {
        return fallback.to_vec();
    };
    entries
        .iter()
        .filter_map(Value::as_str)
        .filter(|id| column_ids.iter().any(|column| column == id))
        .map(str::to_owned)
        .collect()
}

/// `readPersistedTableState`: `{}` for a missing or non-object value.
#[must_use]
pub fn read_persisted_state(value: Option<&Value>) -> Map<String, Value> {
    value
        .filter(|value| value.is_object())
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// `writePersistedTableState`: the old state, the patch, and `updatedAt`.
#[must_use]
pub fn write_persisted_state(state: &Map<String, Value>, patch: &Value, now_ms: i64) -> Value {
    let mut next = state.clone();
    if let Some(patch) = patch.as_object() {
        for (key, value) in patch {
            next.insert(key.clone(), value.clone());
        }
    }
    next.insert("updatedAt".into(), json!(now_ms));
    Value::Object(next)
}

/// The resolved persisted layout.
#[derive(Debug, Clone, PartialEq)]
pub struct PersistedLayout {
    pub column_order: Vec<String>,
    pub column_order_locked: bool,
    pub column_sizing: Vec<(String, i64)>,
    pub column_visibility: Vec<(String, bool)>,
}

/// `usePersistedDataTableLayout`'s initial values.
#[must_use]
pub fn persisted_layout(
    persisted: &Map<String, Value>,
    column_ids: &[String],
    initial_column_order: &[String],
    initial_column_visibility: &[(String, bool)],
) -> PersistedLayout {
    let mut visibility: Vec<(String, bool)> = initial_column_visibility.to_vec();
    for (id, visible) in sanitize_column_visibility(persisted.get("columnVisibility"), column_ids) {
        match visibility.iter_mut().find(|(name, _)| *name == id) {
            Some(slot) => slot.1 = visible,
            None => visibility.push((id, visible)),
        }
    }

    let persisted_order = sanitize_column_order(persisted.get("columnOrder"), column_ids, &[]);
    let column_order = if persisted_order.is_empty() {
        initial_column_order.to_vec()
    } else {
        persisted_order
    };

    PersistedLayout {
        column_order,
        column_order_locked: persisted.get("columnOrderLocked").and_then(Value::as_bool) == Some(true),
        column_sizing: sanitize_column_sizing(persisted.get("columnSizing"), column_ids),
        column_visibility: visibility,
    }
}

#[cfg(test)]
#[path = "tablelayout_tests.rs"]
mod tests;
