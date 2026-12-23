//! Choices, wording and time arithmetic of the page.

use chrono::{DateTime, Datelike, Local, NaiveDate, TimeZone, Timelike};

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
    pub iso_dates: bool,
    pub hour12: bool,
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

/// `1.5` for ninety minutes.
pub fn hours(minutes: i64) -> String {
    format!("{:.1}", minutes as f64 / 60.0)
}

pub fn hours_unit(minutes: i64) -> String {
    // Three minutes would read "0.0h".
    if (1..6).contains(&minutes) {
        return duration(minutes * 60_000);
    }
    format!("{}{}", hours(minutes), i18n::display("view.activity.unit.hours"))
}

pub use crate::i18n::duration::text as duration;

pub fn hour_label(hour: usize, hour12: bool) -> String {
    if !hour12 {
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
pub fn date_text(date: Date, iso: bool) -> String {
    match naive(date) {
        Some(day) if !iso => day.format("%-d %b %Y").to_string(),
        _ => date_key(date),
    }
}

/// `dateKey` as a short axis label.
pub fn short_date(key: &str, iso: bool) -> String {
    if iso {
        return key.get(5..).unwrap_or(key).to_owned();
    }
    parse_date(key)
        .and_then(naive)
        .map_or_else(|| key.to_owned(), |day| day.format("%-d %b").to_string())
}

/// The heading of a journey day: "Mon, 5 Mar 2026".
pub fn day_heading(key: &str, iso: bool) -> String {
    let Some(day) = parse_date(key).and_then(naive) else {
        return key.to_owned();
    };
    let weekday = weekday_name(day.weekday().num_days_from_sunday() as usize);
    let date = if iso { key.to_owned() } else { day.format("%-d %b %Y").to_string() };
    format!("{weekday}, {date}")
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

pub fn clock(ms: i64, hour12: bool) -> String {
    let Some(at) = local(ms) else {
        return String::new();
    };
    if hour12 {
        at.format("%-I:%M %p").to_string()
    } else {
        format!("{:02}:{:02}", at.hour(), at.minute())
    }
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
