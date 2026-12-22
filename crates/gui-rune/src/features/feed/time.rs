//! When something happened, in the viewer's own clock.

use chrono::{DateTime, Datelike, Days, Local, TimeZone};

use super::prefs::Prefs;
use crate::i18n;

fn local(at_ms: i64) -> Option<DateTime<Local>> {
    (at_ms > 0).then(|| Local.timestamp_millis_opt(at_ms).single()).flatten()
}

pub fn clock(at_ms: i64, hour12: bool) -> String {
    let format = if hour12 { "%-I:%M %p" } else { "%H:%M" };
    local(at_ms).map_or_else(|| "-".to_owned(), |time| time.format(format).to_string())
}

/// The full date and time, for a tooltip.
pub fn full(at_ms: i64, hour12: bool) -> String {
    local(at_ms).map_or_else(
        || "-".to_owned(),
        |time| format!("{} {}", time.format("%Y-%m-%d"), clock(at_ms, hour12)),
    )
}

/// The table's date: day and time, the year only when it is not this one.
pub fn short(at_ms: i64, now_ms: i64, hour12: bool) -> String {
    let (Some(time), Some(now)) = (local(at_ms), local(now_ms)) else { return "-".to_owned() };
    let format = if time.year() == now.year() { "%m-%d" } else { "%Y-%m-%d" };
    format!("{} {}", time.format(format), clock(at_ms, hour12))
}

/// The time beside a column row, as the settings ask for it.
pub fn beside(at_ms: i64, now_ms: i64, prefs: &Prefs) -> (String, String) {
    let exact = clock(at_ms, prefs.hour12);
    let ago = crate::feedtime::relative_time(Some(&iso(at_ms)), now_ms);
    if prefs.absolute_time {
        (short(at_ms, now_ms, prefs.hour12), ago)
    } else if at_ms > 0 {
        (ago, full(at_ms, prefs.hour12))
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

pub fn day_heading(at_ms: i64, now_ms: i64) -> String {
    let (Some(time), Some(now)) = (local(at_ms), local(now_ms)) else { return String::new() };
    let day = time.date_naive();
    let today = now.date_naive();
    if day == today {
        i18n::t("ui.feed.today", "Today")
    } else if Some(day) == today.checked_sub_days(Days::new(1)) {
        i18n::t("ui.feed.yesterday", "Yesterday")
    } else if day.year() == today.year() {
        format!("{}, {}", weekday(time.weekday().num_days_from_monday()), time.format("%m-%d"))
    } else {
        format!("{}, {}", weekday(time.weekday().num_days_from_monday()), time.format("%Y-%m-%d"))
    }
}

fn weekday(from_monday: u32) -> String {
    let (key, english) = [
        ("monday", "Monday"),
        ("tuesday", "Tuesday"),
        ("wednesday", "Wednesday"),
        ("thursday", "Thursday"),
        ("friday", "Friday"),
        ("saturday", "Saturday"),
        ("sunday", "Sunday"),
    ][from_monday as usize % 7];
    i18n::t(&format!("ui.feed.{key}"), english)
}

/// A stretch of time, in its two largest units.
pub fn duration(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000;
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m")
    } else {
        format!("{}s", ms.max(0) / 1000)
    }
}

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
