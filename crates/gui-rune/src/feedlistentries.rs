//! `buildFeedListEntries`, ported from
//! `src/features/feed/feedListEntries.ts`.
//!
//! The virtual list's entries: a day heading the first time a calendar day
//! appears, then its rows. Today is seeded as already seen, so the list opens
//! on rows rather than a heading for the current day.

use crate::state::EntryRow;

/// One entry the list draws, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListEntry {
    /// `{ kind: 'day', key: 'day:YYYY-MM-DD' }`.
    Day { key: String, day_key: String },
    /// `{ kind: 'row', key }` — the row's own id.
    Row { key: String, index: usize },
}

impl ListEntry {
    /// The `key` the component gives each entry.
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Self::Day { key, .. } | Self::Row { key, .. } => key,
        }
    }
}

/// `feedLocalDayKey`: the calendar day of a stored timestamp, or an empty string
/// when it does not parse — the component skips a heading for an unparseable
/// date rather than grouping on junk.
#[must_use]
pub fn local_day_key(value: &str) -> String {
    match crate::iso::parse_millis(value) {
        Some(millis) => crate::iso::day_key_from_millis(millis),
        None => String::new(),
    }
}

/// `getFeedRowId`: the key a row is listed under. The hosted records carry no id
/// of their own, so the row's index stands in for it and two rows never collide.
#[must_use]
pub fn row_key(index: usize) -> String {
    format!("feed-row-{index}")
}

/// `buildFeedListEntries`: the headings and rows for a list, with `today_key`
/// (`YYYY-MM-DD`) treated as already seen.
#[must_use]
pub fn build_entries(rows: &[EntryRow], today_key: &str) -> Vec<ListEntry> {
    let mut entries = Vec::with_capacity(rows.len());
    let mut seen: Vec<String> = vec![today_key.to_owned()];
    for (index, row) in rows.iter().enumerate() {
        let day = local_day_key(&row.meta);
        if !day.is_empty() && !seen.iter().any(|key| key == &day) {
            seen.push(day.clone());
            entries.push(ListEntry::Day {
                key: format!("day:{day}"),
                day_key: day,
            });
        }
        entries.push(ListEntry::Row {
            key: row_key(index),
            index,
        });
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(created: &str) -> EntryRow {
        EntryRow {
            primary: "Ada".to_owned(),
            secondary: "GPS".to_owned(),
            meta: created.to_owned(),
            kind: "GPS".to_owned(),
        }
    }

    #[test]
    fn a_day_heading_appears_once_per_new_day() {
        let rows = vec![
            row("2024-03-05T10:00:00Z"),
            row("2024-03-05T09:00:00Z"),
            row("2024-03-04T22:00:00Z"),
        ];
        let entries = build_entries(&rows, "2024-03-06");
        let keys: Vec<&str> = entries.iter().map(ListEntry::key).collect();
        assert_eq!(
            keys,
            vec!["day:2024-03-05", "feed-row-0", "feed-row-1", "day:2024-03-04", "feed-row-2"]
        );
    }

    #[test]
    fn today_is_already_seen() {
        let rows = vec![row("2024-03-05T10:00:00Z")];
        // With today seeded, the first heading only appears on an older day.
        let entries = build_entries(&rows, "2024-03-05");
        assert_eq!(entries.len(), 1);
        assert!(matches!(entries[0], ListEntry::Row { .. }));
        // An empty day key means there is no "today" to skip.
        let entries = build_entries(&rows, "");
        assert_eq!(entries.len(), 2);
        assert!(matches!(entries[0], ListEntry::Day { .. }));
    }

    #[test]
    fn an_unparseable_timestamp_gets_no_heading() {
        let rows = vec![row("not a date"), row("")];
        let entries = build_entries(&rows, "2024-03-05");
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().all(|entry| matches!(entry, ListEntry::Row { .. })));
        assert_eq!(local_day_key("not a date"), "");
        assert_eq!(local_day_key(""), "");
    }

    #[test]
    fn rows_are_listed_under_their_index() {
        let rows = vec![row("2024-03-05T10:00:00Z"), row("2024-03-05T09:00:00Z")];
        let entries = build_entries(&rows, "2024-03-05");
        assert_eq!(entries[0].key(), "feed-row-0");
        assert_eq!(entries[1].key(), "feed-row-1");
        // The index still points at the source row.
        assert!(matches!(entries[0], ListEntry::Row { index: 0, .. }));
    }

    #[test]
    fn an_empty_list_has_no_entries() {
        assert!(build_entries(&[], "2024-03-05").is_empty());
    }
}
