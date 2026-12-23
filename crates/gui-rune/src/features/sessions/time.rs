//! When something happened, in the viewer's own clock.

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveTime, TimeZone, Utc};

use crate::i18n;

pub fn local(at_ms: i64) -> Option<DateTime<Local>> {
    (at_ms > 0).then(|| Local.timestamp_millis_opt(at_ms).single()).flatten()
}

pub fn clock(at_ms: i64, hour12: bool) -> String {
    let format = if hour12 { "%-I:%M %p" } else { "%H:%M" };
    local(at_ms).map_or_else(|| "-".to_owned(), |time| time.format(format).to_string())
}

/// The full date and time.
pub fn full(at_ms: i64, hour12: bool) -> String {
    local(at_ms).map_or_else(
        || "-".to_owned(),
        |time| format!("{} {}", time.format("%Y-%m-%d"), clock(at_ms, hour12)),
    )
}

/// Month, day and time; the year only when it is not this one.
pub fn short(at_ms: i64, hour12: bool) -> String {
    let Some(time) = local(at_ms) else { return "-".to_owned() };
    let format = if time.year() == Local::now().year() { "%m-%d" } else { "%Y-%m-%d" };
    format!("{} {}", time.format(format), clock(at_ms, hour12))
}

pub fn day(at_ms: i64) -> Option<NaiveDate> {
    local(at_ms).map(|time| time.date_naive())
}

/// The heading over a day's visits.
pub fn day_heading(at_ms: i64) -> String {
    let Some(date) = day(at_ms) else { return String::new() };
    let today = Local::now().date_naive();
    let weekday = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ][date.weekday().num_days_from_monday() as usize % 7];
    let weekday = i18n::display(&format!("common.days.{weekday}"));
    if date == today {
        i18n::display("view.notification.feed.today")
    } else if today.pred_opt() == Some(date) {
        i18n::display("view.notification.feed.yesterday")
    } else if date.year() == today.year() {
        format!("{weekday}, {}", date.format("%m-%d"))
    } else {
        format!("{weekday}, {}", date.format("%Y-%m-%d"))
    }
}

/// The range a visit's entries cover.
pub fn range(first_ms: i64, last_ms: i64, hour12: bool) -> String {
    if first_ms > 0 && last_ms > 0 && first_ms != last_ms {
        if day(first_ms) == day(last_ms) {
            format!("{} – {}", clock(first_ms, hour12), clock(last_ms, hour12))
        } else {
            format!("{} – {}", short(first_ms, hour12), short(last_ms, hour12))
        }
    } else {
        clock(first_ms, hour12)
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
