//! Times, durations and pictures, as these three pages show them.

use chrono::{DateTime, Local, NaiveDate, TimeZone};
use rune::{El, SurfaceFit, el, icon};
use rune_kit::Kit;

use crate::state::State;

/// An ISO timestamp in epoch milliseconds, or zero.
pub fn ms(stamp: &str) -> i64 {
    DateTime::parse_from_rfc3339(stamp).map_or(0, |time| time.timestamp_millis().max(0))
}

/// The local day of a moment.
pub fn day_of(at_ms: i64) -> Option<NaiveDate> {
    let time = DateTime::from_timestamp_millis(at_ms).filter(|_| at_ms > 0)?;
    Some(time.with_timezone(&Local).date_naive())
}

/// Local midnight at the start of `day`.
pub fn day_start(day: NaiveDate) -> i64 {
    let midnight = day.and_hms_opt(0, 0, 0).unwrap_or_default();
    Local.from_local_datetime(&midnight).earliest().map_or(0, |time| time.timestamp_millis())
}

pub fn stamp(at_ms: i64, format: &str) -> String {
    match DateTime::from_timestamp_millis(at_ms) {
        Some(time) if at_ms > 0 => time.with_timezone(&Local).format(format).to_string(),
        _ => "\u{2014}".to_owned(),
    }
}

/// The clock time, in the hour style the user chose.
pub fn clock(at_ms: i64, hour12: bool) -> String {
    stamp(at_ms, if hour12 { "%-I:%M %p" } else { "%H:%M" })
}

pub fn clock_seconds(at_ms: i64, hour12: bool) -> String {
    stamp(at_ms, if hour12 { "%-I:%M:%S %p" } else { "%H:%M:%S" })
}

/// A length of time, or a dash for none.
pub fn length(time_ms: i64) -> String {
    if time_ms <= 0 {
        return "\u{2014}".to_owned();
    }
    crate::i18n::duration::precise(time_ms)
}

/// A remote picture cropped to a rounded box, with `fallback` until it is here.
pub fn picture(
    s: &State,
    k: &Kit,
    url: &str,
    size: (f32, f32),
    radius: f32,
    fallback: &'static rune::Icon,
) -> El {
    let frame = el().size(size.0, size.1).radius(radius);
    match s.ui.images.get(&s.backend, url, size.0.max(size.1)) {
        Some(pixels) => frame.pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame
            .fill(k.c.surface_raised)
            .center()
            .child(icon(fallback, (size.1 * 0.4).clamp(14.0, 32.0)).color(k.c.icon_faint)),
    }
}

/// The display choices these pages follow.
#[derive(Debug, Clone)]
pub struct Prefs {
    pub hour12: bool,
    /// Sunday is 0, as the stored preference counts it.
    pub week_starts_on: u32,
    /// Names in a colour of each person's own instead of their rank's.
    pub random_colours: bool,
    pub colour_style: String,
    pub trust_colors: Option<serde_json::Value>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            hour12: false,
            week_starts_on: 1,
            random_colours: false,
            colour_style: "classic".to_owned(),
            trust_colors: None,
        }
    }
}

pub fn load_prefs(s: &mut State) {
    s.backend.blocking(
        "worlds_prefs",
        |host| {
            Ok::<_, String>(Prefs {
                hour12: host.config_bool("dtHour12", false),
                week_starts_on: host.config_string("weekStartsOn", "1").trim().parse().unwrap_or(1)
                    % 7,
                random_colours: host.config_bool("randomUserColours", false),
                colour_style: host.config_string("randomUserColourStyle", "classic"),
                trust_colors: serde_json::from_str(&host.config_string("trustColor", "")).ok(),
            })
        },
        |s, result, _tx| match result {
            Ok(prefs) => s.features.worlds.prefs = prefs,
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
