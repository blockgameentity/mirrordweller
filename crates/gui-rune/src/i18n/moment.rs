//! A moment as the user asks to see it in Settings: the twelve or twenty-four hour clock,
//! and dates in words or, forced, as `2026-12-26`. Every page writes its times through here.

use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Datelike, Local, NaiveDate};

use super::{dates, language};

static HOUR12: AtomicBool = AtomicBool::new(false);
static ISO: AtomicBool = AtomicBool::new(false);

/// Takes the two choices of the "Time & Date" settings.
pub fn set_style(hour12: bool, iso: bool) {
    HOUR12.store(hour12, Ordering::Relaxed);
    ISO.store(iso, Ordering::Relaxed);
}

#[must_use]
pub fn hour12() -> bool {
    HOUR12.load(Ordering::Relaxed)
}

/// Whether dates are forced into digits.
#[must_use]
pub fn iso() -> bool {
    ISO.load(Ordering::Relaxed)
}

/// What cached rows must be drawn again for: another language, clock or form of date.
#[must_use]
pub fn style() -> (&'static str, bool, bool) {
    (language(), hour12(), iso())
}

fn pattern(hour12: bool, seconds: bool) -> &'static str {
    match (hour12, seconds) {
        (true, true) => "%-I:%M:%S %p",
        (true, false) => "%-I:%M %p",
        (false, true) => "%H:%M:%S",
        (false, false) => "%H:%M",
    }
}

/// "20:10"
#[must_use]
pub fn clock<Z: chrono::TimeZone>(at: &DateTime<Z>) -> String
where
    Z::Offset: std::fmt::Display,
{
    at.format(pattern(hour12(), false)).to_string()
}

/// "20:10:35"
#[must_use]
pub fn clock_seconds(at: &DateTime<Local>) -> String {
    at.format(pattern(hour12(), true)).to_string()
}

/// A wide date of this year with its clock, to measure a column by.
#[must_use]
pub fn sample() -> String {
    let at = Local::now().date_naive().with_ordinal(360).and_then(|day| day.and_hms_opt(12, 58, 0));
    at.and_then(|at| at.and_local_timezone(Local).earliest()).map_or_else(String::new, |at| recent(&at))
}

/// The room a clock takes in a small-print column.
#[must_use]
pub fn clock_width() -> f32 {
    if hour12() { 58.0 } else { 40.0 }
}

/// "26 Dec", and the year too when it is not this one.
#[must_use]
pub fn day(day: NaiveDate) -> String {
    if day.year() == Local::now().year() { dates::short_no_year(day) } else { dates::short(day) }
}

/// The heading over what happened on `day`: "Today", "Yesterday", "Thursday, 24 December".
#[must_use]
pub fn heading(day: NaiveDate) -> String {
    let today = Local::now().date_naive();
    if day == today {
        super::display("view.notification.feed.today")
    } else if today.pred_opt() == Some(day) {
        super::display("view.notification.feed.yesterday")
    } else if day.year() == today.year() {
        dates::capital(&dates::full_no_year(day))
    } else {
        dates::capital(&dates::full(day))
    }
}

fn joined(code: &str, digits: bool, day: &str, clock: &str) -> String {
    // Written in characters or digits, a date ends clearly enough without a comma.
    let comma = if digits || matches!(code, "ja" | "ko" | "zh-CN" | "zh-TW") { "" } else { "," };
    format!("{day}{comma} {clock}")
}

/// "26 Dec 2026, 20:10"
#[must_use]
pub fn full(at: &DateTime<Local>) -> String {
    joined(language(), iso(), &dates::short(at.date_naive()), &clock(at))
}

/// "26 Dec, 20:10", for lists: the year only when it is not this one.
#[must_use]
pub fn recent(at: &DateTime<Local>) -> String {
    joined(language(), iso(), &day(at.date_naive()), &clock(at))
}

/// The same on two lines, for a column too narrow for one.
#[must_use]
pub fn stacked(at: &DateTime<Local>) -> String {
    format!("{}\n{}", day(at.date_naive()), clock(at))
}

/// The moment `ms` after the epoch in the user's own time; none for a time never set.
#[must_use]
pub fn local(ms: i64) -> Option<DateTime<Local>> {
    let at = DateTime::from_timestamp_millis(ms).filter(|_| ms > 0)?;
    Some(at.with_timezone(&Local))
}

/// `text`, a stored timestamp, as `write` puts it, or as it came when it is none.
#[must_use]
pub fn written(text: &str, write: fn(&DateTime<Local>) -> String) -> String {
    DateTime::parse_from_rfc3339(text.trim())
        .map_or_else(|_| text.to_owned(), |at| write(&at.with_timezone(&Local)))
}

/// `text`, a stored timestamp or a bare `2026-12-26`, as "26 Dec 2026".
#[must_use]
pub fn written_day(text: &str) -> String {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d")
        .map_or_else(|_| written(text, |at| dates::short(at.date_naive())), dates::short)
}

#[cfg(test)]
mod tests {
    use super::{full, joined, pattern, written, written_day};
    use chrono::NaiveDate;

    #[test]
    fn the_clock_follows_the_hour_style() {
        let at = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap().and_hms_opt(20, 5, 9).unwrap();
        assert_eq!(at.format(pattern(false, false)).to_string(), "20:05");
        assert_eq!(at.format(pattern(true, false)).to_string(), "8:05 PM");
        assert_eq!(at.format(pattern(true, true)).to_string(), "8:05:09 PM");
    }

    #[test]
    fn a_comma_only_where_words_need_one() {
        assert_eq!(joined("en", false, "26 Dec", "20:05"), "26 Dec, 20:05");
        assert_eq!(joined("en", true, "2026-12-26", "20:05"), "2026-12-26 20:05");
        assert_eq!(joined("ja", false, "12月26日", "20:05"), "12月26日 20:05");
    }

    #[test]
    fn what_is_no_timestamp_stays_as_it_came() {
        assert_eq!(written("soon", full), "soon");
        assert_eq!(written("", full), "");
        assert_eq!(written_day("2023-10-27"), "27 Oct 2023");
        assert_eq!(written_day("some day"), "some day");
    }
}
