//! When something happened, in the viewer's own clock.

use super::prefs::Prefs;
use crate::i18n::moment::{self, local};

pub fn clock(at_ms: i64) -> String {
    local(at_ms).map_or_else(|| "-".to_owned(), |at| moment::clock(&at))
}

/// The full date and time, for a tooltip.
pub fn full(at_ms: i64) -> String {
    local(at_ms).map_or_else(|| "-".to_owned(), |at| moment::full(&at))
}

/// The table's date: day and time, the year only when it is not this one.
pub fn short(at_ms: i64) -> String {
    local(at_ms).map_or_else(|| "-".to_owned(), |at| moment::recent(&at))
}

/// The time beside a column row, as the settings ask for it.
pub fn beside(at_ms: i64, now_ms: i64, prefs: &Prefs) -> (String, String) {
    let exact = clock(at_ms);
    let ago = crate::feedtime::relative_time(Some(&iso(at_ms)), now_ms);
    if prefs.absolute_time {
        (short(at_ms), ago)
    } else if at_ms > 0 {
        (ago, full(at_ms))
    } else {
        ("-".to_owned(), exact)
    }
}

fn iso(at_ms: i64) -> String {
    local(at_ms).map(|time| time.to_rfc3339()).unwrap_or_default()
}

/// The calendar day, `YYYY-MM-DD`, that entries are grouped by.
pub fn day_key(at_ms: i64) -> String {
    local(at_ms).map(|time| time.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

pub fn day_heading(at_ms: i64) -> String {
    local(at_ms).map_or_else(String::new, |at| moment::heading(at.date_naive()))
}

pub use crate::i18n::duration::text as duration;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stay_reads_in_its_two_largest_units() {
        assert_eq!(duration(5_000), "5s");
        assert_eq!(duration(65 * 60_000), "1h 5m");
        assert_eq!(duration(26 * 3_600_000), "1d 2h");
    }
}
