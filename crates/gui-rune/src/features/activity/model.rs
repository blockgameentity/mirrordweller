//! Choices, wording and time arithmetic of the page.

use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone};

use crate::activity::{CompanionOrder, Date};
use crate::i18n;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Overview,
    Journey,
}

impl Mode {
    pub fn parse(value: &str) -> Self {
        if value == "journey" {
            Self::Journey
        } else {
            Self::Overview
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::Journey => "journey",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Standard,
    Compact,
    Dense,
}

impl Density {
    pub const ALL: [Self; 3] = [Self::Standard, Self::Compact, Self::Dense];

    pub fn parse(value: &str) -> Self {
        match value {
            "compact" => Self::Compact,
            "dense" => Self::Dense,
            _ => Self::Standard,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Compact => "compact",
            Self::Dense => "dense",
        }
    }

    /// How many strangers of a small instance, and how many photos, to show.
    pub fn limits(self) -> (usize, usize) {
        match self {
            Self::Standard => (4, 6),
            Self::Compact => (3, 4),
            Self::Dense => (2, 3),
        }
    }
}

/// The saved settings.
#[derive(Debug, Clone)]
pub struct Prefs {
    pub loaded: bool,
    pub mode: Mode,
    pub range: &'static str,
    pub order: CompanionOrder,
    pub show_home: bool,
    pub density: Density,
    /// 0 is Sunday.
    pub week_start: u8,
    /// Friends' VRC+ cosmetics in the journey.
    pub frames: bool,
    pub nameplates: bool,
}

pub fn utc_offset_minutes() -> i64 {
    i64::from(Local::now().offset().local_minus_utc()) / 60
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// The unit a figure in hours carries, as the lengths of time beside it write it.
pub fn hour_unit() -> String {
    i18n::display("common.time_units_short.h")
}

/// `1.5` for ninety minutes.
pub fn hours(minutes: i64) -> String {
    i18n::tenths(minutes as f64 / 60.0)
}

/// `18m`, `1h 53m`, and from ten hours on `42h`: the minutes say nothing any more, and days
/// would be hard to compare.
pub fn spent(minutes: i64) -> String {
    match minutes {
        ..=0 => measured(0, &hour_unit()),
        1..600 => duration(minutes * 60_000),
        _ => measured(i18n::number((minutes + 30) / 60), &hour_unit()),
    }
}

/// The width of a column of [`spent`]: some languages write the units in words.
pub fn spent_width() -> f32 {
    let minute = i18n::display("common.time_units_short.m");
    if hour_unit().chars().chain(minute.chars()).count() > 2 { 74.0 } else { 58.0 }
}

pub use crate::i18n::duration::{measured, text as duration};

pub fn hour_label(hour: usize) -> String {
    if !i18n::moment::hour12() {
        return format!("{hour:02}:00");
    }
    let shown = match hour % 12 {
        0 => 12,
        other => other,
    };
    format!("{shown} {}", if hour < 12 { "AM" } else { "PM" })
}

fn naive(date: Date) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(date.year as i32, date.month0 as u32 + 1, date.day as u32)
}

pub fn parse_date(value: &str) -> Option<Date> {
    let date = NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()?;
    Some(Date { year: date.year().into(), month0: date.month0().into(), day: date.day().into() })
}

pub fn date_key(date: Date) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month0 + 1, date.day)
}

/// A full date in the user's chosen style.
pub fn date_text(date: Date) -> String {
    match naive(date) {
        Some(day) if !i18n::moment::iso() => i18n::dates::short(day),
        _ => date_key(date),
    }
}

/// `dateKey` as a short axis label.
pub fn short_date(key: &str) -> String {
    parse_date(key)
        .and_then(naive)
        .map_or_else(|| key.to_owned(), i18n::dates::short_no_year)
}

/// The heading of a journey day.
pub fn day_heading(key: &str) -> String {
    parse_date(key).and_then(naive).map_or_else(|| key.to_owned(), i18n::moment::heading)
}

pub fn weekday_name(from_sunday: usize) -> String {
    const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
    i18n::display(&format!("dialog.user.activity.days.{}", DAYS[from_sunday % 7]))
}

fn local(ms: i64) -> Option<DateTime<Local>> {
    Local.timestamp_millis_opt(ms).single()
}

pub fn local_day(ms: i64) -> String {
    local(ms).map_or_else(String::new, |at| at.format("%Y-%m-%d").to_string())
}

pub fn clock(ms: i64) -> String {
    local(ms).map_or_else(String::new, |at| i18n::moment::clock(&at))
}

/// Local midnight at the start of `key` and of the day after.
pub fn day_bounds(key: &str) -> Option<(i64, i64)> {
    let day = parse_date(key).and_then(naive)?;
    let start = |day: NaiveDate| {
        Local
            .from_local_datetime(&day.and_hms_opt(0, 0, 0)?)
            .earliest()
            .map(|at| at.timestamp_millis())
    };
    Some((start(day)?, start(day.succ_opt()?)?))
}
