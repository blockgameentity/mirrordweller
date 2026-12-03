//! Browse-history virtual rows, ported 1:1 from
//! `src/features/browse-history/browseHistoryRows.ts`.

use crate::virtualrows::{Positioned, Row, position_rows};

/// `BROWSE_HISTORY_CARD_HEIGHT`.
pub const CARD_HEIGHT: f32 = 64.0;
/// `BROWSE_HISTORY_GRID_GAP`.
pub const GRID_GAP: f32 = 8.0;
/// `BROWSE_HISTORY_HEADING_HEIGHT`.
pub const HEADING_HEIGHT: f32 = 32.0;

/// A browse-history entry: only the fields the row builder reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub last_viewed_at: String,
}

/// One virtual row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualRow {
    /// The day heading.
    Heading { day_key: String },
    /// A horizontal band of cards.
    Cards {
        day_key: String,
        from: usize,
        items: Vec<Item>,
    },
}

impl VirtualRow {
    /// The row's height, as the web model sets it.
    #[must_use]
    pub fn height(&self) -> f32 {
        match self {
            Self::Heading { .. } => HEADING_HEIGHT,
            Self::Cards { .. } => CARD_HEIGHT + GRID_GAP,
        }
    }

    /// The row's stable key.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Self::Heading { day_key } => format!("heading:{day_key}"),
            Self::Cards { day_key, from, .. } => format!("cards:{day_key}:{from}"),
        }
    }
}

/// `browseHistoryDayKey`: the `YYYY-MM-DD` of a timestamp in the host's local
/// time; unparseable input is returned verbatim.
///
/// The web build formats a `Date` in local time. This port reads the calendar
/// day straight from the ISO timestamp, which is the value the app stores, and
/// leaves anything else untouched.
#[must_use]
pub fn day_key(value: &str) -> String {
    crate::iso::day_key(value)
}

/// `buildBrowseHistoryRows`: groups consecutive items by day, emits a heading
/// per day and one row per `column_count` cards.
#[must_use]
pub fn build_rows(items: &[Item], column_count: usize) -> Positioned<VirtualRow> {
    let columns = column_count.max(1);
    let mut rows: Vec<VirtualRow> = Vec::new();
    let mut current_day = String::new();
    let mut day_items: Vec<Item> = Vec::new();

    let append_day = |current_day: &str, day_items: &mut Vec<Item>, rows: &mut Vec<VirtualRow>| {
        if current_day.is_empty() || day_items.is_empty() {
            return;
        }
        rows.push(VirtualRow::Heading {
            day_key: current_day.to_owned(),
        });
        let mut index = 0;
        while index < day_items.len() {
            let end = (index + columns).min(day_items.len());
            rows.push(VirtualRow::Cards {
                day_key: current_day.to_owned(),
                from: index,
                items: day_items[index..end].to_vec(),
            });
            index += columns;
        }
    };

    for item in items {
        let key = day_key(&item.last_viewed_at);
        if !current_day.is_empty() && current_day != key {
            append_day(&current_day, &mut day_items, &mut rows);
            day_items.clear();
        }
        current_day = key;
        day_items.push(item.clone());
    }
    append_day(&current_day, &mut day_items, &mut rows);

    let sized: Vec<(VirtualRow, f32)> = rows.into_iter().map(|row| {
        let height = row.height();
        (row, height)
    }).collect();
    position_rows(&sized)
}

/// Re-exported so callers can name the positioned type without importing both.
pub type PositionedRows = Positioned<VirtualRow>;

/// A row plus its position, as `position_rows` produced it.
pub type SizedRow = Row<VirtualRow>;

#[cfg(test)]
mod tests {
    use super::*;

    fn item(at: &str) -> Item {
        Item {
            last_viewed_at: at.to_owned(),
        }
    }

    #[test]
    fn day_keys_are_the_calendar_day() {
        assert_eq!(day_key("2024-03-05T07:08:09Z"), "2024-03-05");
        assert_eq!(day_key("2024-12-31T23:59:59.999Z"), "2024-12-31");
        // Unparseable values come back verbatim, as the web build does.
        assert_eq!(day_key("not a date"), "not a date");
        assert_eq!(day_key(""), "");
        assert_eq!(day_key("2024-00-10T00:00:00Z"), "2024-00-10T00:00:00Z");
    }

    #[test]
    fn one_day_emits_a_heading_and_bands_of_cards() {
        let items: Vec<Item> = (0..5).map(|i| item(&format!("2024-03-05T0{i}:00:00Z"))).collect();
        let positioned = build_rows(&items, 2);
        let keys: Vec<String> = positioned.rows.iter().map(|r| r.item.key()).collect();
        assert_eq!(
            keys,
            vec!["heading:2024-03-05", "cards:2024-03-05:0", "cards:2024-03-05:2", "cards:2024-03-05:4"]
        );
        // The last band holds the single leftover card.
        match &positioned.rows[3].item {
            VirtualRow::Cards { items, from, .. } => {
                assert_eq!(*from, 4);
                assert_eq!(items.len(), 1);
            }
            other => panic!("expected cards, got {other:?}"),
        }
        // One heading plus three card bands.
        let expected = HEADING_HEIGHT + 3.0 * (CARD_HEIGHT + GRID_GAP);
        assert!((positioned.total_height - expected).abs() < f32::EPSILON);
    }

    #[test]
    fn two_days_get_two_headings_and_tops_accumulate() {
        let items = vec![
            item("2024-03-05T10:00:00Z"),
            item("2024-03-06T10:00:00Z"),
        ];
        let positioned = build_rows(&items, 4);
        let keys: Vec<String> = positioned.rows.iter().map(|r| r.item.key()).collect();
        assert_eq!(
            keys,
            vec!["heading:2024-03-05", "cards:2024-03-05:0", "heading:2024-03-06", "cards:2024-03-06:0"]
        );
        assert_eq!(positioned.rows[0].top, 0.0);
        assert_eq!(positioned.rows[1].top, HEADING_HEIGHT);
        assert_eq!(positioned.rows[2].top, HEADING_HEIGHT + CARD_HEIGHT + GRID_GAP);
        assert_eq!(positioned.rows[3].top, HEADING_HEIGHT * 2.0 + CARD_HEIGHT + GRID_GAP);
    }

    #[test]
    fn non_consecutive_days_are_not_merged() {
        let items = vec![
            item("2024-03-05T10:00:00Z"),
            item("2024-03-06T10:00:00Z"),
            item("2024-03-05T10:00:00Z"),
        ];
        let positioned = build_rows(&items, 1);
        let headings = positioned
            .rows
            .iter()
            .filter(|r| matches!(r.item, VirtualRow::Heading { .. }))
            .count();
        assert_eq!(headings, 3);
    }

    #[test]
    fn a_column_count_below_one_is_clamped() {
        let items = vec![item("2024-03-05T10:00:00Z"), item("2024-03-05T11:00:00Z")];
        let positioned = build_rows(&items, 0);
        let cards = positioned
            .rows
            .iter()
            .filter(|r| matches!(r.item, VirtualRow::Cards { .. }))
            .count();
        assert_eq!(cards, 2);
        // A column count larger than the day's items still emits one band.
        let positioned = build_rows(&items, 1000);
        let cards = positioned
            .rows
            .iter()
            .filter(|r| matches!(r.item, VirtualRow::Cards { .. }))
            .count();
        assert_eq!(cards, 1);
    }

    #[test]
    fn an_empty_input_has_no_rows() {
        let positioned = build_rows(&[], 3);
        assert!(positioned.rows.is_empty());
        assert_eq!(positioned.total_height, 0.0);
    }
}
