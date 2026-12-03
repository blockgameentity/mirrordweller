//! Activity page model, ported 1:1 from
//! `src/features/activity/activityPageModel.ts`.

use serde_json::Value;

const DAY_MS: i64 = 86_400_000;
const MINUTE_MS: i64 = 60_000;
const HOURS_PER_DAY: usize = 24;
const LATE_NIGHT_HOURS: [usize; 6] = [0, 1, 2, 3, 4, 5];
const MIN_ACCESS_SHARE_PERCENT: u32 = 1;

/// `ACTIVITY_PAGE_CONFIG_KEYS`.
pub static CONFIG_KEYS: [(&str, &str); 3] = [
    ("range", "VRCX_ActivityPageRange"),
    ("showHomeWorld", "VRCX_ActivityPageShowHomeWorld"),
    ("companionOrder", "VRCX_ActivityPageCompanionOrder"),
];

/// `ACTIVITY_PAGE_RANGE_KEY` and friends, in `CONFIG_KEYS` order.
pub fn config_key(name: &str) -> Option<&'static str> {
    CONFIG_KEYS
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| *value)
}

/// `ActivityCompanionOrder`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionOrder {
    Minutes,
    Days,
}

/// `DEFAULT_COMPANION_ORDER`.
pub const DEFAULT_COMPANION_ORDER: CompanionOrder = CompanionOrder::Minutes;

/// `normalizeCompanionOrder`.
#[must_use]
pub fn normalize_companion_order(value: Option<&str>) -> CompanionOrder {
    match value {
        Some("days") => CompanionOrder::Days,
        Some("minutes") => CompanionOrder::Minutes,
        _ => DEFAULT_COMPANION_ORDER,
    }
}

/// `homeWorldIdFrom`: a `wrld_` location's world id, else empty.
#[must_use]
pub fn home_world_id(home_location: Option<&Value>) -> String {
    let Some(value) = home_location.and_then(Value::as_str) else {
        return String::new();
    };
    let trimmed = value.trim();
    if !trimmed.starts_with("wrld_") {
        return String::new();
    }
    trimmed.split(':').next().unwrap_or("").to_owned()
}

/// `ACTIVITY_RANGES`.
pub static RANGES: &[&str] = &["all", "30", "90", "180", "365"];

/// `DEFAULT_ACTIVITY_RANGE`.
pub const DEFAULT_RANGE: &str = "30";

/// `normalizeActivityRange`.
#[must_use]
pub fn normalize_range(value: Option<&str>) -> &'static str {
    match value {
        Some(value) if RANGES.contains(&value) => RANGES
            .iter()
            .find(|range| **range == value)
            .copied()
            .unwrap_or(DEFAULT_RANGE),
        _ => DEFAULT_RANGE,
    }
}

/// `rangeDaysFor`: `all` is unbounded, i.e. zero days.
#[must_use]
pub fn range_days(range: &str) -> i64 {
    if range == "all" {
        return 0;
    }
    range.parse().unwrap_or(0)
}

/// A UTC offset in minutes, east positive.
pub type OffsetMinutes = i64;

/// `localDayEndMs`: the end of the local day containing `ms`.
#[must_use]
pub fn local_day_end_ms(ms: i64, offset_minutes: OffsetMinutes) -> i64 {
    let offset_ms = offset_minutes * MINUTE_MS;
    // `Math.floor` on integers is floor division, which `div_euclid` matches.
    (ms + offset_ms).div_euclid(DAY_MS) * DAY_MS + DAY_MS - offset_ms
}

/// The fields of `ActivityPageView` this module reads.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub range_days: i64,
    pub window_from_ms: i64,
    pub window_to_ms: i64,
    pub utc_offset_minutes: OffsetMinutes,
    /// `coverage.firstSourceAt`, as stored text.
    pub first_source_at: Option<String>,
}

/// `ActivityWindowOverride`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowOverride {
    pub range_days: i64,
    pub window_to_ms: i64,
    pub custom: bool,
}

/// `windowEndsNow`.
#[must_use]
pub fn window_ends_now(view: &View, now_ms: i64) -> bool {
    view.window_to_ms >= local_day_end_ms(now_ms, view.utc_offset_minutes)
}

/// `canPageBack`: there is a bounded range and data older than the window.
#[must_use]
pub fn can_page_back(view: &View) -> bool {
    let Some(first) = view.first_source_at.as_deref() else {
        return false;
    };
    let Some(first_ms) = crate::iso::parse_millis(first) else {
        return false;
    };
    view.range_days > 0 && first_ms < view.window_from_ms
}

/// `previousWindow`.
#[must_use]
pub fn previous_window(view: &View, override_window: Option<WindowOverride>) -> WindowOverride {
    WindowOverride {
        range_days: view.range_days,
        window_to_ms: view.window_from_ms,
        custom: override_window.is_some_and(|o| o.custom),
    }
}

/// `nextWindow`: `None` when the window already ends at the current local day
/// and the user has not built a custom window.
#[must_use]
pub fn next_window(
    view: &View,
    override_window: Option<WindowOverride>,
    now_ms: i64,
) -> Option<WindowOverride> {
    let current_end_ms = local_day_end_ms(now_ms, view.utc_offset_minutes);
    let next_to_ms = (view.window_to_ms + view.range_days * DAY_MS).min(current_end_ms);
    let custom = override_window.is_some_and(|o| o.custom);
    if next_to_ms >= current_end_ms && !custom {
        return None;
    }
    Some(WindowOverride {
        range_days: view.range_days,
        window_to_ms: next_to_ms,
        custom,
    })
}

/// A calendar date, as the three fields the picker reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: i64,
    pub month0: i64,
    pub day: i64,
}

/// `Date.UTC(y, m, d)`, in milliseconds.
fn utc_date_ms(date: Date) -> i64 {
    // Days from the civil date, so any month/day overflow is handled the same
    // way `Date.UTC` handles it.
    let mut year = date.year;
    let mut month = date.month0;
    year += month.div_euclid(12);
    month = month.rem_euclid(12);
    let normalized = Date {
        year,
        month0: month,
        day: date.day,
    };
    days_from_civil(normalized.year, normalized.month0 + 1, normalized.day) * DAY_MS
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `customWindow`: a window covering both days, inclusive.
#[must_use]
pub fn custom_window(from: Date, to: Date, offset_minutes: OffsetMinutes) -> WindowOverride {
    let from_day = utc_date_ms(from);
    let to_day = utc_date_ms(to);
    let start = from_day.min(to_day);
    let end = from_day.max(to_day);
    // Both are exact multiples of a day, so the division is exact.
    let range_days = (end - start) / DAY_MS + 1;
    WindowOverride {
        range_days,
        window_to_ms: end + DAY_MS - offset_minutes * MINUTE_MS,
        custom: true,
    }
}

/// A parsed `YYYY-MM-DD` key. Non-numeric parts read as zero and the month is
/// clamped, as the web fallback does.
pub fn parse_local_date(date_key: &str) -> Date {
    let mut parts = date_key.split('-');
    let number = |value: Option<&str>| -> i64 {
        value
            .map(str::trim)
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(0)
    };
    let year = number(parts.next());
    let month = number(parts.next());
    let day = number(parts.next());
    Date {
        year,
        month0: (month - 1).max(0),
        day: if day == 0 { 1 } else { day },
    }
}

/// `dateKeyAt`: the `YYYY-MM-DD` of a local date.
#[must_use]
pub fn date_key_at(ms: i64, offset_minutes: OffsetMinutes) -> String {
    let Some(date) = chrono::DateTime::from_timestamp_millis(ms + offset_minutes * MINUTE_MS) else {
        return String::new();
    };
    use chrono::Datelike as _;
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

/// `windowDateRange`, as date keys: the first and last local day the window
/// covers.
#[must_use]
pub fn window_date_range(window: WindowOverride, offset_minutes: OffsetMinutes) -> (String, String) {
    (
        date_key_at(
            window.window_to_ms - window.range_days * DAY_MS,
            offset_minutes,
        ),
        date_key_at(window.window_to_ms - 1, offset_minutes),
    )
}

#[path = "activity_part.rs"]
mod part;
pub use part::*;
