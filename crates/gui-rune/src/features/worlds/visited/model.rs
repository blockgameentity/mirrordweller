//! Visits as plain data: searching, sorting and grouping them.

use chrono::{Datelike, NaiveDate};

use super::super::dates::{Range, Span};
use super::super::util;

pub use super::super::visit::Visit;

impl Visit {
    fn matches(&self, needle: &str) -> bool {
        let owner = self.owner().map(|(_, id)| id).unwrap_or_default();
        [&self.created_at, &self.location, &self.world_name, &self.group_name, &owner]
            .iter()
            .any(|part| part.to_lowercase().contains(needle))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Date,
    Location,
    Duration,
}

/// The indexes of the visits the search and range leave, in order.
pub fn shown(
    rows: &[Visit],
    query: &str,
    range: Range,
    sort: Sort,
    ascending: bool,
) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    let mut at: Vec<usize> = (0..rows.len())
        .filter(|&i| {
            let row = &rows[i];
            let in_range = crate::instancehistory::is_empty(range)
                || (row.joined_ms() > 0 && range.contains(row.joined_ms()));
            in_range && (needle.is_empty() || row.matches(&needle))
        })
        .collect();
    let place = |row: &Visit| {
        format!("{} {} {}", row.world_name, row.group_name, row.location).to_lowercase()
    };
    at.sort_by(|&a, &b| {
        let (a, b) = (&rows[a], &rows[b]);
        let order = match sort {
            Sort::Date => std::cmp::Ordering::Equal,
            Sort::Duration => a.time.cmp(&b.time),
            Sort::Location => place(a).cmp(&place(b)),
        };
        let order = order.then_with(|| a.joined_ms().cmp(&b.joined_ms()));
        if ascending {
            order
        } else {
            order.reverse()
        }
    });
    at
}

/// A day's visits, latest first.
pub fn of_day(rows: &[Visit], day: NaiveDate) -> Vec<usize> {
    let mut at: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].day() == Some(day)).collect();
    at.sort_by_key(|&i| std::cmp::Reverse(rows[i].left_ms()));
    at
}

/// The days that hold a visit, latest first.
pub fn days(rows: &[Visit]) -> Vec<NaiveDate> {
    let mut days: Vec<NaiveDate> = rows.iter().filter_map(Visit::day).collect();
    days.sort_by(|a, b| b.cmp(a));
    days.dedup();
    days
}

/// A line of the list: a heading or one visit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Head(String),
    Visit(usize),
}

/// By day when days hold several visits, else by month; only date order has
/// headings. Also says whether the rows need their own date.
pub fn lines(rows: &[Visit], order: &[usize], grouped: bool) -> (Vec<Line>, bool) {
    let dates: Vec<Option<NaiveDate>> =
        order.iter().map(|&i| util::day_of(rows[i].joined_ms())).collect();
    if !grouped || order.is_empty() {
        return (order.iter().map(|&i| Line::Visit(i)).collect(), true);
    }
    let mut distinct = dates.clone();
    distinct.sort();
    distinct.dedup();
    let by_day = order.len() >= 2 * distinct.len();
    let mut lines = Vec::new();
    let mut current = String::new();
    for (&i, date) in order.iter().zip(dates) {
        let label = date.map_or_else(
            || "\u{2014}".to_owned(),
            |date| {
                if by_day {
                    format!("{date} \u{b7} {}", date.weekday())
                } else {
                    format!("{}-{:02}", date.year(), date.month())
                }
            },
        );
        if label != current {
            lines.push(Line::Head(label.clone()));
            current = label;
        }
        lines.push(Line::Visit(i));
    }
    (lines, !by_day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(at: &str, place: &str, time: i64) -> Visit {
        Visit { created_at: at.to_owned(), location: place.to_owned(), time, ..Visit::default() }
    }

    #[test]
    fn search_range_and_sort_narrow_the_history() {
        let rows = [
            visit("2026-03-01T10:00:00Z", "wrld_a:1", 10),
            visit("2026-03-03T10:00:00Z", "wrld_b:2", 30),
            visit("2026-03-05T10:00:00Z", "wrld_a:3", 20),
        ];
        let all = Range::default();
        assert_eq!(shown(&rows, "", all, Sort::Date, false), [2, 1, 0]);
        assert_eq!(shown(&rows, "WRLD_A", all, Sort::Duration, true), [0, 2]);
        let range = Range { from: Some(util::ms("2026-03-02T00:00:00Z")), to: None };
        assert_eq!(shown(&rows, "", range, Sort::Date, true), [1, 2]);
    }

    #[test]
    fn headings_follow_how_busy_the_days_are() {
        let busy = [
            visit("2026-03-01T12:00:00Z", "a:1", 1),
            visit("2026-03-01T12:30:00Z", "a:2", 1),
        ];
        let (lines_busy, row_dates) = lines(&busy, &[1, 0], true);
        assert_eq!(lines_busy.len(), 3);
        assert!(!row_dates);
        let sparse = [
            visit("2026-03-01T12:00:00Z", "a:1", 1),
            visit("2026-03-09T12:00:00Z", "a:2", 1),
        ];
        let (grouped, row_dates) = lines(&sparse, &[1, 0], true);
        assert_eq!(grouped[0], Line::Head("2026-03".to_owned()));
        assert!(row_dates);
    }
}
