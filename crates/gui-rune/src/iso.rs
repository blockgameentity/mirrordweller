//! ISO 8601 timestamp parsing.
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
}
