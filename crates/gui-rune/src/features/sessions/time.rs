//! When something happened, in the viewer's own clock.

use chrono::{Local, NaiveDate, NaiveTime, TimeZone, Utc};

use crate::i18n::moment;

pub use crate::i18n::moment::local;

pub fn clock(at_ms: i64) -> String {
    local(at_ms).map_or_else(|| "-".to_owned(), |at| moment::clock(&at))
}

/// The full date and time.
pub fn full(at_ms: i64) -> String {
    local(at_ms).map_or_else(|| "-".to_owned(), |at| moment::full(&at))
}

/// Month, day and time; the year only when it is not this one.
pub fn short(at_ms: i64) -> String {
    local(at_ms).map_or_else(|| "-".to_owned(), |at| moment::recent(&at))
}

pub fn day(at_ms: i64) -> Option<NaiveDate> {
    local(at_ms).map(|time| time.date_naive())
}

/// The heading over a day's visits.
pub fn day_heading(at_ms: i64) -> String {
    day(at_ms).map_or_else(String::new, moment::heading)
}

/// The range a visit's entries cover.
pub fn range(first_ms: i64, last_ms: i64) -> String {
    if first_ms > 0 && last_ms > 0 && first_ms != last_ms {
        if day(first_ms) == day(last_ms) {
            format!("{} – {}", clock(first_ms), clock(last_ms))
        } else {
            format!("{} – {}", short(first_ms), short(last_ms))
        }
    } else {
        clock(first_ms)
    }
}

pub use crate::i18n::duration::text as duration;

/// An instant as the database and React write it.
pub fn iso(day: NaiveDate, time: NaiveTime) -> String {
    Local
        .from_local_datetime(&day.and_time(time))
        .earliest()
        .map(|at| at.with_timezone(&Utc).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
        .unwrap_or_default()
}

/// A stored date range end: an instant, or a bare day.
pub fn parse_stored(value: &str, end: bool) -> Option<(NaiveDate, NaiveTime)> {
    if let Ok(day) = NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d") {
        let time = if end { NaiveTime::from_hms_opt(23, 59, 0) } else { Some(NaiveTime::MIN) };
        return Some((day, time?));
    }
    let at = local(crate::iso::parse_millis(value)?)?;
    Some((at.date_naive(), at.time()))
}
