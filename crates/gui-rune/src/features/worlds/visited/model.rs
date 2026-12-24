//! Visits as plain data: searching, sorting and grouping them.

use chrono::{Datelike, NaiveDate};

use super::super::dates::{Range, Span};
use super::super::util;

pub use super::super::visit::Visit;

fn contains_ascii_ci(haystack: &str, needle_lower: &str) -> bool {
    if haystack.is_ascii() && needle_lower.is_ascii() {
        let h = haystack.as_bytes();
        let n = needle_lower.as_bytes();
        if n.is_empty() {
            return true;
        }
        if n.len() > h.len() {
            return false;
        }
        return h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    haystack.to_lowercase().contains(needle_lower)
}

impl Visit {
    fn matches(&self, needle: &str) -> bool {
        if contains_ascii_ci(&self.created_at, needle)
            || contains_ascii_ci(&self.location, needle)
            || contains_ascii_ci(&self.world_name, needle)
            || contains_ascii_ci(&self.group_name, needle)
        {
            return true;
        }
        self.owner().is_some_and(|(_, id)| contains_ascii_ci(&id, needle))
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
    let range_empty = crate::instancehistory::is_empty(range);
    let mut keyed: Vec<(usize, i64)> = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let joined = row.joined_ms();
        let in_range = range_empty || (joined > 0 && range.contains(joined));
        if in_range && (needle.is_empty() || row.matches(&needle)) {
            keyed.push((i, joined));
        }
    }
    match sort {
        Sort::Date => {
            keyed.sort_by(|a, b| {
                let order = a.1.cmp(&b.1);
                if ascending { order } else { order.reverse() }
            });
            keyed.into_iter().map(|(i, _)| i).collect()
        }
        Sort::Duration => {
            keyed.sort_by(|a, b| {
                let order = rows[a.0].time.cmp(&rows[b.0].time).then_with(|| a.1.cmp(&b.1));
                if ascending { order } else { order.reverse() }
            });
            keyed.into_iter().map(|(i, _)| i).collect()
        }
        Sort::Location => {
            let mut located: Vec<(usize, i64, String)> = keyed
                .into_iter()
                .map(|(i, joined)| {
                    let row = &rows[i];
                    let place =
                        format!("{} {} {}", row.world_name, row.group_name, row.location)
                            .to_lowercase();
                    (i, joined, place)
                })
                .collect();
            located.sort_by(|a, b| {
                let order = a.2.cmp(&b.2).then_with(|| a.1.cmp(&b.1));
                if ascending { order } else { order.reverse() }
            });
            located.into_iter().map(|(i, _, _)| i).collect()
        }
    }
}

/// A day's visits, latest first.
pub fn of_day(rows: &[Visit], day: NaiveDate) -> Vec<usize> {
    let mut keyed: Vec<(usize, i64)> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.day() == Some(day))
        .map(|(i, row)| (i, row.left_ms()))
        .collect();
    keyed.sort_by_key(|&(_, left)| std::cmp::Reverse(left));
    keyed.into_iter().map(|(i, _)| i).collect()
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
    if !grouped || order.is_empty() {
        return (order.iter().map(|&i| Line::Visit(i)).collect(), true);
    }
    let dates: Vec<Option<NaiveDate>> =
        order.iter().map(|&i| util::day_of(rows[i].joined_ms())).collect();
    let mut distinct = dates.clone();
    distinct.sort_unstable();
    distinct.dedup();
    let by_day = order.len() >= 2 * distinct.len();
    let mut lines = Vec::with_capacity(order.len() + distinct.len());
    let mut current: Option<Option<(i32, u32, u32)>> = None;
    for (&i, date) in order.iter().zip(dates) {
        let bucket = date.map(|d| {
            if by_day {
                (d.year(), d.month(), d.day())
            } else {
                (d.year(), d.month(), 0)
            }
        });
        if current != Some(bucket) {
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
            lines.push(Line::Head(label));
            current = Some(bucket);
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
