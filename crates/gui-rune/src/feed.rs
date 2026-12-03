//! Feed paging and column density, ported 1:1 from
//! `src/features/feed/feedPaging.ts` and `src/features/feed/feedColumnsDensity.ts`.

use std::collections::BTreeSet;

use serde_json::Value;

/// `FEED_PAGE_SIZE`.
pub const PAGE_SIZE: usize = 80;

/// `DEFAULT_FEED_COLUMN_DENSITY`.
pub const DEFAULT_DENSITY: Density = Density::Compact;

/// `FeedColumnDensity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Compact,
    Dense,
}

impl Density {
    /// The density's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Dense => "dense",
        }
    }

    /// `getFeedColumnDensityConfig`'s row height.
    #[must_use]
    pub fn row_height(self) -> f32 {
        match self {
            Self::Compact => 60.0,
            Self::Dense => 48.0,
        }
    }

    /// Whether the row draws an avatar.
    #[must_use]
    pub fn show_avatar(self) -> bool {
        matches!(self, Self::Compact)
    }

    /// The avatar size, zero when no avatar is drawn.
    #[must_use]
    pub fn avatar_size(self) -> f32 {
        match self {
            Self::Compact => 32.0,
            Self::Dense => 0.0,
        }
    }
}

/// `FEED_COLUMN_DENSITY_OPTIONS`: the value and label key the picker offers.
pub static DENSITY_OPTIONS: [(&str, &str); 2] = [
    ("compact", "view.feed.columns.density_options.compact"),
    ("dense", "view.feed.columns.density_options.dense"),
];

/// `sanitizeFeedColumnDensity`.
#[must_use]
pub fn sanitize_density(value: Option<&str>) -> Density {
    match value.map(str::trim) {
        Some("compact") => Density::Compact,
        Some("dense") => Density::Dense,
        _ => DEFAULT_DENSITY,
    }
}

/// `retainFeedRowWindow`: keeps the newest or oldest `max_rows` rows.
#[must_use]
pub fn retain_window<T: Clone>(rows: &[T], max_rows: Option<usize>, latest: bool) -> Vec<T> {
    let limit = max_rows.filter(|max| *max > 0).unwrap_or(PAGE_SIZE);
    if rows.len() <= limit {
        return rows.to_vec();
    }
    if latest {
        rows[..limit].to_vec()
    } else {
        rows[rows.len() - limit..].to_vec()
    }
}

/// A feed row's identity, as `getFeedRowId` builds it.
#[must_use]
pub fn row_id(row: &Value) -> String {
    let source_rank = row.get("sourceRank").and_then(Value::as_i64).unwrap_or(0);
    let row_id = row.get("rowId").and_then(Value::as_i64).unwrap_or(0);
    format!(
        "{}:{}:{}",
        row.get("type").and_then(Value::as_str).unwrap_or(""),
        source_rank,
        row_id
    )
}

/// `normalizeFeedId`: a trimmed string, or empty.
#[must_use]
pub fn normalize_feed_id(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string().trim().to_owned(),
    }
}

/// A cursor into the feed's keyset pagination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    pub created_at: String,
    pub source_rank: i64,
    pub row_id: i64,
}

/// `resolveFeedCursor`: a cursor, or `None` when the row cannot supply one.
#[must_use]
pub fn resolve_cursor(row: &Value) -> Option<Cursor> {
    let created_at = normalize_feed_id(row.get("created_at"));
    if created_at.is_empty() {
        return None;
    }
    let source_rank = row.get("sourceRank")?.as_i64()?;
    let row_id = row.get("rowId")?.as_i64()?;
    Some(Cursor {
        created_at,
        source_rank,
        row_id,
    })
}

/// `resolveLastFeedCursor`: the cursor of the last row that has one.
#[must_use]
pub fn last_cursor(rows: &[Value]) -> Option<Cursor> {
    rows.iter().rev().find_map(resolve_cursor)
}

/// `appendUniqueFeedRows`: appends rows whose id is not present yet.
#[must_use]
pub fn append_unique(current: &[Value], next: &[Value]) -> Vec<Value> {
    let mut seen: BTreeSet<String> = current.iter().map(row_id).collect();
    let mut output = current.to_vec();
    for row in next {
        let key = row_id(row);
        if seen.insert(key) {
            output.push(row.clone());
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn make_row(kind: &str, source_rank: i64, row_id: i64, created: Option<&str>) -> Value {
        let mut value = json!({ "type": kind, "sourceRank": source_rank, "rowId": row_id });
        if let Some(created) = created {
            value["created_at"] = json!(created);
        }
        value
    }

    #[test]
    fn densities_carry_their_layout_values() {
        assert_eq!(Density::Compact.row_height(), 60.0);
        assert_eq!(Density::Dense.row_height(), 48.0);
        assert!(Density::Compact.show_avatar());
        assert!(!Density::Dense.show_avatar());
        assert_eq!(Density::Compact.avatar_size(), 32.0);
        assert_eq!(Density::Dense.avatar_size(), 0.0);
        assert_eq!(DENSITY_OPTIONS.len(), 2);
        assert_eq!(Density::Compact.key(), "compact");
    }

    #[test]
    fn density_sanitises_to_the_default() {
        assert_eq!(sanitize_density(Some("compact")), Density::Compact);
        assert_eq!(sanitize_density(Some(" dense ")), Density::Dense);
        assert_eq!(sanitize_density(Some("nonsense")), DEFAULT_DENSITY);
        assert_eq!(sanitize_density(None), DEFAULT_DENSITY);
        assert_eq!(sanitize_density(Some("")), DEFAULT_DENSITY);
    }

    #[test]
    fn the_window_keeps_the_requested_edge() {
        let rows: Vec<u32> = (0..10).collect();
        assert_eq!(retain_window(&rows, Some(3), true), vec![0, 1, 2]);
        assert_eq!(retain_window(&rows, Some(3), false), vec![7, 8, 9]);
        // A list within the limit is untouched.
        assert_eq!(retain_window(&rows, Some(100), true), rows);
        // A missing or zero limit uses the page size, which is larger here.
        assert_eq!(retain_window(&rows, None, true), rows);
        assert_eq!(retain_window(&rows, Some(0), false), rows);
        assert!(retain_window::<u32>(&[], Some(3), true).is_empty());
    }

    #[test]
    fn the_page_size_grows_the_window() {
        let rows: Vec<u32> = (0..(PAGE_SIZE as u32 + 10)).collect();
        assert_eq!(retain_window(&rows, None, true).len(), PAGE_SIZE);
        assert_eq!(retain_window(&rows, None, false).len(), PAGE_SIZE);
        // The newest edge starts at zero; the oldest ends at the last row.
        assert_eq!(retain_window(&rows, None, true)[0], 0);
        assert_eq!(
            retain_window(&rows, None, false).last().copied(),
            Some(PAGE_SIZE as u32 + 9)
        );
    }

    #[test]
    fn row_ids_join_type_and_rank_and_index() {
        let row = make_row("GPS", 2, 7, Some("x"));
        assert_eq!(row_id(&row), "GPS:2:7");
        // Missing fields become zero and an empty type.
        assert_eq!(row_id(&json!({})), ":0:0");
    }

    #[test]
    fn cursors_need_a_timestamp_and_both_numbers() {
        let complete = make_row("GPS", 1, 2, Some("2024-03-05T00:00:00Z"));
        assert_eq!(
            resolve_cursor(&complete),
            Some(Cursor {
                created_at: "2024-03-05T00:00:00Z".to_owned(),
                source_rank: 1,
                row_id: 2,
            })
        );
        assert!(resolve_cursor(&make_row("GPS", 1, 2, None)).is_none());
        assert!(resolve_cursor(&make_row("GPS", 1, 2, Some("  "))).is_none());
        assert!(resolve_cursor(&json!({ "created_at": "x" })).is_none());
        assert!(resolve_cursor(&json!({ "created_at": "x", "sourceRank": 1 })).is_none());
        // A non-numeric rank is not a cursor.
        assert!(resolve_cursor(&json!({
            "created_at": "x",
            "sourceRank": "one",
            "rowId": 2
        }))
        .is_none());
    }

    #[test]
    fn the_last_cursor_comes_from_the_last_usable_row() {
        let rows = vec![
            make_row("GPS", 1, 1, Some("a")),
            make_row("GPS", 2, 2, None),
            make_row("GPS", 3, 3, Some("c")),
            make_row("GPS", 4, 4, None),
        ];
        let cursor = last_cursor(&rows).expect("cursor");
        assert_eq!(cursor.row_id, 3);
        assert!(last_cursor(&[]).is_none());
        assert!(last_cursor(&[make_row("GPS", 1, 1, None)]).is_none());
    }

    #[test]
    fn appending_drops_rows_already_present() {
        let current = vec![make_row("GPS", 1, 1, Some("a")), make_row("GPS", 2, 2, Some("b"))];
        let next = vec![
            make_row("GPS", 2, 2, Some("b")),
            make_row("GPS", 3, 3, Some("c")),
            make_row("GPS", 3, 3, Some("duplicate in the same batch")),
        ];
        let merged = append_unique(&current, &next);
        assert_eq!(merged.len(), 3);
        assert_eq!(row_id(&merged[2]), "GPS:3:3");
        // Nothing new leaves the list alone.
        assert_eq!(append_unique(&current, &[]).len(), 2);
        assert_eq!(append_unique(&[], &next).len(), 2);
    }

    #[test]
    fn ids_normalise_their_json_forms() {
        assert_eq!(normalize_feed_id(Some(&json!(" x "))), "x");
        assert_eq!(normalize_feed_id(Some(&json!(42))), "42");
        assert_eq!(normalize_feed_id(Some(&json!(null))), "");
        assert_eq!(normalize_feed_id(None), "");
    }
}
