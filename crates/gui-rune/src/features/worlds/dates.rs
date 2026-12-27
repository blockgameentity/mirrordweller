//! Instance history's date range over the shared picker: what a chosen range
//! means to the queries, and the one-day grid the chart view uses.

use chrono::{DateTime, Local, NaiveDateTime};

use super::util;
use crate::state::State;
use crate::ui::date_range::{self, Options, local_ms};

pub use crate::instancehistory::Range;
pub use crate::ui::date_range::{Day, Picker, month_grid as grid, month_of, step_month as shift};

/// What a range means to the pages that filter by it.
pub trait Span {
    fn contains(self, at_ms: i64) -> bool;
    /// The two ends as the host's queries take them.
    fn iso(self) -> (String, String);
    fn label(self) -> String;
}

impl Span for Range {
    fn contains(self, at_ms: i64) -> bool {
        self.from.is_none_or(|from| at_ms >= from) && self.to.is_none_or(|to| at_ms <= to)
    }

    fn iso(self) -> (String, String) {
        let iso = |at: Option<i64>| {
            at.and_then(chrono::DateTime::from_timestamp_millis).map_or_else(String::new, |time| {
                time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
            })
        };
        (iso(self.from), iso(self.to))
    }

    fn label(self) -> String {
        let end = |at: Option<i64>| {
            at.map_or_else(|| "\u{2026}".to_owned(), |at| util::written(at, crate::i18n::moment::recent))
        };
        format!("{} \u{2013} {}", end(self.from), end(self.to))
    }
}

/// To the minute, with no limit.
pub fn options(s: &State) -> Options {
    Options { step: Some(1), week_starts_on: s.features.worlds.prefs.week_starts_on, ..Options::default() }
}

/// The picker showing `range`.
pub fn picker(s: &State, range: Range) -> Picker {
    let local = |at: Option<i64>| -> Option<NaiveDateTime> {
        at.and_then(DateTime::from_timestamp_millis).map(|at| at.with_timezone(&Local).naive_local())
    };
    Picker::new(date_range::Range { from: local(range.from), to: local(range.to) }, options(s))
}

pub fn range_of(chosen: date_range::Range) -> Range {
    Range { from: chosen.from.and_then(local_ms), to: chosen.to.and_then(local_ms) }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    #[test]
    fn a_chosen_range_covers_both_whole_days() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 3, d).unwrap_or_default();
        let state = State::default();
        let mut picker = Picker::default();
        picker.pick(day(9), None);
        picker.pick(day(2), None);
        let range = range_of(picker.range(options(&state)).unwrap_or_default());
        assert_eq!(range.from, Some(util::day_start(day(2))));
        assert_eq!(range.to, Some(util::day_start(day(10)) - 1));
    }
}
