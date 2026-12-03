//! The status bar formatters, ported from
//! `src/components/layout/status-bar/statusBarFormat.ts`.
//!
//! These are pure, so they are covered by unit tests instead of a screenshot.

/// `SECOND_MS`.
pub const SECOND_MS: u64 = 1000;
/// `SECONDS_PER_MINUTE`.
pub const SECONDS_PER_MINUTE: u64 = 60;
/// `SECONDS_PER_HOUR`.
pub const SECONDS_PER_HOUR: u64 = 3600;

/// The fields of the status bar that can be hidden, from
/// `StatusBarVisibilityKey`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Segment {
    Vrchat,
    Steamvr,
    Proxy,
    Ws,
    InstanceQueue,
    NowPlaying,
    Uptime,
    Zoom,
    Clocks,
    Servers,
}

impl Segment {
    /// Every segment, in the order the bar draws them.
    pub const ALL: [Segment; 10] = [
        Segment::Vrchat,
        Segment::Steamvr,
        Segment::Proxy,
        Segment::Ws,
        Segment::InstanceQueue,
        Segment::NowPlaying,
        Segment::Uptime,
        Segment::Zoom,
        Segment::Clocks,
        Segment::Servers,
    ];

    /// The option key the preference is stored under.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Vrchat => "vrchat",
            Self::Steamvr => "steamvr",
            Self::Proxy => "proxy",
            Self::Ws => "ws",
            Self::InstanceQueue => "instanceQueue",
            Self::NowPlaying => "nowPlaying",
            Self::Uptime => "uptime",
            Self::Zoom => "zoom",
            Self::Clocks => "clocks",
            Self::Servers => "servers",
        }
    }
}

/// Which segments are visible. The web build defaults every one of them on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visibility {
    bits: u16,
}

impl Default for Visibility {
    /// `DEFAULT_VISIBILITY`: every segment shows except the app uptime.
    fn default() -> Self {
        Self::from_fn(|segment| segment != Segment::Uptime)
    }
}

impl Visibility {
    /// Whether `segment` shows.
    #[must_use]
    pub fn is_visible(self, segment: Segment) -> bool {
        let index = Segment::ALL.iter().position(|s| *s == segment).unwrap_or(usize::MAX);
        index < Segment::ALL.len() && self.bits & (1 << index) != 0
    }

    /// Shows or hides one segment.
    pub fn set(&mut self, segment: Segment, visible: bool) {
        if let Some(index) = Segment::ALL.iter().position(|s| *s == segment) {
            if visible {
                self.bits |= 1 << index;
            } else {
                self.bits &= !(1 << index);
            }
        }
    }

    /// Builds a visibility from a predicate, for reading preferences.
    #[must_use]
    pub fn from_fn(mut f: impl FnMut(Segment) -> bool) -> Self {
        let mut visibility = Self { bits: 0 };
        for segment in Segment::ALL {
            visibility.set(segment, f(segment));
        }
        visibility
    }
}

fn duration_parts(ms: i64) -> (u64, u64, u64) {
    let safe_seconds = (ms.max(0) as u64) / SECOND_MS;
    let hours = safe_seconds / SECONDS_PER_HOUR;
    let minutes = (safe_seconds % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE;
    let seconds = safe_seconds % SECONDS_PER_MINUTE;
    (hours, minutes, seconds)
}

/// `formatDuration`: `HH:MM:SS` once there is an hour, `MM:SS` before that.
#[must_use]
pub fn format_duration(ms: i64) -> String {
    let (hours, minutes, seconds) = duration_parts(ms);
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// `formatAppUptime`: always `HH:MM:SS`, hours uncapped.
#[must_use]
pub fn format_app_uptime(ms: i64) -> String {
    let (hours, minutes, seconds) = duration_parts(ms);
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

/// Formats a clock offset as `UTC+9` / `UTC-3:30` / `UTC`, matching the labels
/// the status bar's clock segments show.
#[must_use]
pub fn format_clock_label(offset_minutes: i32) -> String {
    if offset_minutes == 0 {
        return "UTC".to_owned();
    }
    let sign = if offset_minutes > 0 { '+' } else { '-' };
    let magnitude = offset_minutes.unsigned_abs();
    let hours = magnitude / 60;
    let minutes = magnitude % 60;
    if minutes == 0 {
        format!("UTC{sign}{hours}")
    } else {
        format!("UTC{sign}{hours}:{minutes:02}")
    }
}

/// `formatStatusDate`: `MM/DD HH:MM`, or empty when the value is missing or
/// unparseable.
#[must_use]
pub fn format_status_date(value: Option<&str>) -> String {
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return String::new();
    };
    crate::iso::status_date(Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_switch_to_hours_when_they_have_them() {
        assert_eq!(format_duration(0), "00:00");
        assert_eq!(format_duration(999), "00:00");
        assert_eq!(format_duration(1000), "00:01");
        assert_eq!(format_duration(59_000), "00:59");
        assert_eq!(format_duration(60_000), "01:00");
        assert_eq!(format_duration(3_599_000), "59:59");
        assert_eq!(format_duration(3_600_000), "01:00:00");
        assert_eq!(format_duration(3_661_000), "01:01:01");
        // Negative input clamps to zero instead of wrapping.
        assert_eq!(format_duration(-5_000), "00:00");
    }

    #[test]
    fn uptime_always_shows_hours() {
        assert_eq!(format_app_uptime(0), "00:00:00");
        assert_eq!(format_app_uptime(59_000), "00:00:59");
        assert_eq!(format_app_uptime(7_320_000), "02:02:00");
        assert_eq!(format_app_uptime(360_000_000), "100:00:00");
    }

    #[test]
    fn clocks_render_offsets() {
        assert_eq!(format_clock_label(0), "UTC");
        assert_eq!(format_clock_label(540), "UTC+9");
        assert_eq!(format_clock_label(-300), "UTC-5");
        assert_eq!(format_clock_label(330), "UTC+5:30");
        assert_eq!(format_clock_label(-210), "UTC-3:30");
    }

    #[test]
    fn status_dates_render_or_stay_empty() {
        assert_eq!(format_status_date(None), "");
        assert_eq!(format_status_date(Some("")), "");
        assert_eq!(format_status_date(Some("not a date")), "");
        assert_eq!(format_status_date(Some("2024-03-05T07:08:09Z")), "03/05 07:08");
        assert_eq!(format_status_date(Some("1970-01-01T00:00:00Z")), "01/01 00:00");
        assert_eq!(format_status_date(Some("2024-12-31T23:59:00Z")), "12/31 23:59");
        // A zone is honoured: 23:59+09 is 14:59 UTC the same day.
        assert_eq!(format_status_date(Some("2024-12-31T23:59:00+09:00")), "12/31 14:59");
    }

    #[test]
    fn every_segment_is_visible_by_default_and_toggles_independently() {
        let mut visibility = Visibility::default();
        // `DEFAULT_VISIBILITY` shows every segment but the app uptime.
        for segment in Segment::ALL {
            assert_eq!(
                visibility.is_visible(segment),
                segment != Segment::Uptime,
                "{segment:?}"
            );
        }
        visibility.set(Segment::Uptime, true);
        assert!(visibility.is_visible(Segment::Uptime));
        visibility.set(Segment::Uptime, false);
        assert!(!visibility.is_visible(Segment::Uptime));
        assert!(visibility.is_visible(Segment::Clocks));

        let only_clocks = Visibility::from_fn(|s| s == Segment::Clocks);
        assert!(only_clocks.is_visible(Segment::Clocks));
        assert!(!only_clocks.is_visible(Segment::Vrchat));
        assert!(!only_clocks.is_visible(Segment::Servers));
    }

    #[test]
    fn segment_keys_match_the_preference_record() {
        let keys: Vec<&str> = Segment::ALL.iter().map(|s| s.key()).collect();
        assert_eq!(
            keys,
            vec![
                "vrchat", "steamvr", "proxy", "ws", "instanceQueue", "nowPlaying", "uptime", "zoom",
                "clocks", "servers",
            ]
        );
    }
}
