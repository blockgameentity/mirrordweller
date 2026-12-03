//! ISO 8601 timestamp parsing, shared by the status bar and the notification
//! drawer.
//!
//! This replaces two hand-rolled parsers with `chrono`, which is on the blessed
//! crate list and already a workspace dependency: one implementation, one set of
//! edge cases, and it understands every timestamp shape the VRChat API returns
//! (`Z`, `±HH:MM`, fractional seconds, a missing zone).

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};

/// Parses a timestamp into milliseconds since the Unix epoch.
///
/// Accepts RFC 3339 (`2024-03-05T07:08:09Z`, `...+09:00`, with or without
/// fractional seconds) and a bare naive `YYYY-MM-DDTHH:MM[:SS]`, which is read
/// as UTC. Anything else, including the app's sentinels, is `None`.
#[must_use]
pub fn parse_millis(value: &str) -> Option<i64> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(parsed) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(parsed.with_timezone(&Utc).timestamp_millis());
    }
    // The API also returns naive timestamps with no zone designator.
    for format in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M:%S"] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, format) {
            return Utc.from_utc_datetime(&naive).timestamp_millis().into();
        }
    }
    None
}

/// A calendar day, as `YYYY-MM-DD`, from a stored timestamp.
///
/// Returns the input verbatim when it is not a timestamp, which is what the web
/// browse-history grouping does with an unparseable `lastViewedAt`.
#[must_use]
pub fn day_key(value: &str) -> String {
    parse_millis(value)
        .and_then(|millis| Utc.timestamp_millis_opt(millis).single())
        .map(|date| date.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| value.to_owned())
}

/// A calendar day, as `YYYY-MM-DD`, from milliseconds since the epoch.
#[must_use]
pub fn day_key_from_millis(millis: i64) -> String {
    Utc.timestamp_millis_opt(millis)
        .single()
        .map(|date| date.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// `MM/DD HH:MM`, or empty when the value is missing or unparseable.
#[must_use]
pub fn status_date(value: Option<&str>) -> String {
    let Some(value) = value.filter(|v| !v.trim().is_empty()) else {
        return String::new();
    };
    parse_millis(value)
        .and_then(|millis| Utc.timestamp_millis_opt(millis).single())
        .map(|date| date.format("%m/%d %H:%M").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_timestamps_parse_with_every_zone_shape() {
        assert_eq!(parse_millis("2024-03-05T07:08:09Z"), Some(1_709_622_489_000));
        assert_eq!(parse_millis("2024-03-05T07:08:09+00:00"), Some(1_709_622_489_000));
        // +09:00 is nine hours earlier in UTC.
        assert_eq!(parse_millis("2024-03-05T16:08:09+09:00"), Some(1_709_622_489_000));
        assert_eq!(parse_millis("2024-03-05T02:08:09-05:00"), Some(1_709_622_489_000));
        // Fractional seconds truncate to the millisecond.
        assert_eq!(parse_millis("2024-03-05T07:08:09.123Z"), Some(1_709_622_489_123));
        assert_eq!(parse_millis("2024-03-05T07:08:09.999999Z"), Some(1_709_622_489_999));
        assert_eq!(parse_millis("1970-01-01T00:00:00Z"), Some(0));
    }

    #[test]
    fn naive_timestamps_are_read_as_utc() {
        assert_eq!(parse_millis("2024-03-05T07:08:09"), Some(1_709_622_489_000));
        assert_eq!(parse_millis("2024-03-05T07:08"), Some(1_709_622_480_000));
        assert_eq!(parse_millis("2024-03-05 07:08:09"), Some(1_709_622_489_000));
        assert_eq!(parse_millis("  2024-03-05T07:08:09Z  "), Some(1_709_622_489_000));
    }

    #[test]
    fn junk_and_sentinels_do_not_parse() {
        for value in [
            "",
            "   ",
            "not a date",
            "offline",
            "private",
            "2024-13-05T07:08:09Z",
            "2024-02-30T00:00:00Z",
            "2024-03-05",
            "1709622489",
        ] {
            assert_eq!(parse_millis(value), None, "{value}");
        }
    }

    #[test]
    fn day_keys_are_utc_days_and_fall_through_on_junk() {
        assert_eq!(day_key("2024-03-05T23:59:59Z"), "2024-03-05");
        assert_eq!(day_key("2024-03-05T00:00:00Z"), "2024-03-05");
        // 23:00Z on the 5th is 08:00+09 on the 6th, but the key stays UTC.
        assert_eq!(day_key("2024-03-05T23:00:00+09:00"), "2024-03-05");
        assert_eq!(day_key("nope"), "nope");
        assert_eq!(day_key(""), "");
    }

    #[test]
    fn status_dates_format_or_stay_empty() {
        assert_eq!(status_date(Some("2024-03-05T07:08:09Z")), "03/05 07:08");
        assert_eq!(status_date(Some("1970-01-01T00:00:00Z")), "01/01 00:00");
        assert_eq!(status_date(Some("2024-12-31T23:59:00Z")), "12/31 23:59");
        assert_eq!(status_date(None), "");
        assert_eq!(status_date(Some("")), "");
        assert_eq!(status_date(Some("   ")), "");
        assert_eq!(status_date(Some("offline")), "");
    }
}
