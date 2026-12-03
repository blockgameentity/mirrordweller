//! The clock segments and the offline-record indicator, ported from
//! `statusBarClocks.ts`, `TimeSegments.tsx` and `OfflineRecordIndicator.tsx`.

/// `HOUR_MS`.
pub const HOUR_MS: i64 = 3_600_000;

/// `normalizeUtcHour`: rounded, clamped to `-12..=14`, and a non-finite value
/// becomes zero.
#[must_use]
pub fn normalize_utc_hour(value: f64) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    value.round().clamp(-12.0, 14.0) as i32
}

/// The `UTC+N` / `UTC-N` label, with a sign for a non-negative offset.
#[must_use]
pub fn format_utc_hour(offset: i32) -> String {
    let normalized = normalize_utc_hour(f64::from(offset));
    format!(
        "UTC{}{}",
        if normalized >= 0 { "+" } else { "" },
        normalized
    )
}

/// `TIMEZONE_OPTIONS`: 27 entries from `-12` to `+14`.
#[must_use]
pub fn timezone_options() -> Vec<(i32, String)> {
    (-12..=14).map(|value| (value, format_utc_hour(value))).collect()
}

/// `parseClockOffset`: a number, a numeric string, a `UTC±h[:mm]` string, or a
/// timezone name. Every failure path yields zero, as the source's `catch` does.
/// A timezone *name* needs a locale database, so it resolves to zero here
/// rather than guessing — the shell stores numeric offsets.
#[must_use]
pub fn parse_clock_offset(value: &str) -> i32 {
    let trimmed = value.trim();
    if let Ok(number) = trimmed.parse::<f64>() {
        return normalize_utc_hour(number);
    }
    parse_utc_offset(trimmed).unwrap_or(0)
}

/// The `UTC±h[:mm]` form on its own, which is also what the timezone-name
/// branch produces once a database resolves it.
#[must_use]
pub fn parse_utc_offset(trimmed: &str) -> Option<i32> {
    let rest = trimmed
        .strip_prefix("UTC")
        .or_else(|| trimmed.strip_prefix("utc"))?;
    let (sign, rest) = match rest.as_bytes().first()? {
        b'+' => (1.0, &rest[1..]),
        b'-' => (-1.0, &rest[1..]),
        _ => return None,
    };
    let (hours, minutes) = match rest.split_once(':') {
        Some((hours, minutes)) => (hours, Some(minutes)),
        None => (rest, None),
    };
    let hours: f64 = hours.parse().ok()?;
    let minutes: f64 = match minutes {
        Some(minutes) => minutes.parse().ok()?,
        None => 0.0,
    };
    if hours < 0.0 || minutes < 0.0 {
        return None;
    }
    Some(normalize_utc_hour(sign * (hours + minutes / 60.0)))
}

/// `formatClock`: `HH:MM UTC±N`, with the time shifted by the offset.
#[must_use]
pub fn format_clock(now_ms: i64, offset: i32) -> String {
    let shifted = now_ms + i64::from(normalize_utc_hour(f64::from(offset))) * HOUR_MS;
    let hours_of_day = shifted.div_euclid(HOUR_MS).rem_euclid(24);
    let minutes = shifted.div_euclid(60_000).rem_euclid(60);
    format!(
        "{:02}:{:02} {}",
        hours_of_day,
        minutes,
        format_utc_hour(offset)
    )
}

/// `getDefaultClockOffset`: the partner timezone, five hours behind a
/// non-negative local offset and nine ahead of a negative one.
#[must_use]
pub fn default_clock_offset(local_offset: i32) -> i32 {
    if local_offset >= 0 {
        -5
    } else {
        9
    }
}

/// `createDefaultClocks`: the partner zone, the local zone, then UTC.
#[must_use]
pub fn default_clocks(local_offset_minutes: i32) -> Vec<i32> {
    // `-getTimezoneOffset() / 60` in the source, so the sign flips.
    let local_offset = normalize_utc_hour(f64::from(-local_offset_minutes) / 60.0);
    vec![default_clock_offset(local_offset), local_offset, 0]
}

/// `OfflineRecordHealthLevel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthLevel {
    Ok,
    Warning,
    Error,
}

impl HealthLevel {
    /// Whether the level takes the tertiary colour rather than a status colour.
    #[must_use]
    pub fn is_ok(self) -> bool {
        self == Self::Ok
    }
}

/// The indicator's state, as `OfflineRecordIndicator` derives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfflineRecordIcon {
    Cloud,
    CloudOff,
    CloudExclamation,
    CloudSync,
    CloudCheck,
}

/// The inputs the indicator reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfflineRecordState {
    /// Whether a user is signed in: no indicator at all without one.
    pub has_user: bool,
    /// No configuration, or connected with no credentials.
    pub inactive: bool,
    /// The resolved health, `Ok` when the probe has nothing to say.
    pub health: HealthLevel,
    /// The last sync failed, which forces the error level.
    pub sync_failed: bool,
    /// The sync animation's phase, if one is playing.
    pub phase: SyncPhase,
}

/// The sync animation's phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncPhase {
    Idle,
    Syncing,
    Success,
}

impl Default for OfflineRecordState {
    fn default() -> Self {
        Self {
            has_user: false,
            inactive: false,
            health: HealthLevel::Ok,
            sync_failed: false,
            phase: SyncPhase::Idle,
        }
    }
}

/// The icon and level the indicator shows, or `None` when it is hidden.
#[must_use]
pub fn offline_record_icon(state: &OfflineRecordState) -> Option<(OfflineRecordIcon, HealthLevel)> {
    if !state.has_user {
        return None;
    }
    let (mut icon, mut level) = if state.inactive {
        (OfflineRecordIcon::CloudOff, HealthLevel::Ok)
    } else if state.sync_failed || !state.health.is_ok() {
        let level = if state.sync_failed {
            HealthLevel::Error
        } else {
            state.health
        };
        (OfflineRecordIcon::CloudExclamation, level)
    } else {
        (OfflineRecordIcon::Cloud, state.health)
    };
    match state.phase {
        SyncPhase::Syncing => icon = OfflineRecordIcon::CloudSync,
        SyncPhase::Success => icon = OfflineRecordIcon::CloudCheck,
        SyncPhase::Idle => {}
    }
    Some((icon, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_utc_hour_is_rounded_clamped_and_finite() {
        assert_eq!(normalize_utc_hour(5.4), 5);
        assert_eq!(normalize_utc_hour(5.5), 6);
        assert_eq!(normalize_utc_hour(-99.0), -12);
        assert_eq!(normalize_utc_hour(99.0), 14);
        assert_eq!(normalize_utc_hour(f64::NAN), 0);
        assert_eq!(normalize_utc_hour(f64::INFINITY), 0);
    }

    #[test]
    fn the_label_shows_a_sign_only_for_non_negative_offsets() {
        assert_eq!(format_utc_hour(0), "UTC+0");
        assert_eq!(format_utc_hour(5), "UTC+5");
        assert_eq!(format_utc_hour(-5), "UTC-5");
        assert_eq!(format_utc_hour(-40), "UTC-12");
    }

    #[test]
    fn the_options_run_from_minus_twelve_to_plus_fourteen() {
        let options = timezone_options();
        assert_eq!(options.len(), 27);
        assert_eq!(options[0], (-12, "UTC-12".to_owned()));
        assert_eq!(options[26], (14, "UTC+14".to_owned()));
        assert_eq!(options[12], (0, "UTC+0".to_owned()));
    }

    #[test]
    fn the_clock_offset_parses_numbers_utc_forms_and_rejects_the_rest() {
        assert_eq!(parse_clock_offset("5"), 5);
        assert_eq!(parse_clock_offset(" 5 "), 5);
        assert_eq!(parse_clock_offset("-3.4"), -3);
        assert_eq!(parse_clock_offset("UTC+5"), 5);
        assert_eq!(parse_clock_offset("utc-5:30"), -6);
        assert_eq!(parse_clock_offset("UTC+05:00"), 5);
        // Unparseable values fall to zero rather than an error.
        assert_eq!(parse_clock_offset(""), 0);
        assert_eq!(parse_clock_offset("Europe/London"), 0);
        assert_eq!(parse_clock_offset("UTC"), 0);
        assert_eq!(parse_clock_offset("UTC*5"), 0);
        assert_eq!(parse_clock_offset("UTC+5:99"), 6);
    }

    #[test]
    fn the_clock_is_the_shifted_time_with_its_label() {
        // Midnight UTC at offset 0, and the same instants shifted.
        assert_eq!(format_clock(0, 0), "00:00 UTC+0");
        assert_eq!(format_clock(0, 5), "05:00 UTC+5");
        assert_eq!(format_clock(0, -5), "19:00 UTC-5");
        assert_eq!(format_clock(90_000, 0), "00:01 UTC+0");
        // A negative instant still reads as a real time of day.
        assert_eq!(format_clock(-1, 0), "23:59 UTC+0");
    }

    #[test]
    fn the_default_clocks_are_the_partner_zone_then_local_then_utc() {
        assert_eq!(default_clock_offset(0), -5);
        assert_eq!(default_clock_offset(-5), 9);
        // A UTC+2 local zone (-120 minutes offset) pairs with -5.
        assert_eq!(default_clocks(-120), vec![-5, 2, 0]);
        // A UTC-5 local zone (300 minutes) pairs with +9.
        assert_eq!(default_clocks(300), vec![9, -5, 0]);
    }

    #[test]
    fn the_offline_indicator_is_hidden_without_a_user() {
        assert_eq!(offline_record_icon(&OfflineRecordState::default()), None);
    }

    #[test]
    fn an_inactive_probe_draws_the_off_cloud_at_the_ok_level() {
        let state = OfflineRecordState {
            has_user: true,
            inactive: true,
            health: HealthLevel::Warning,
            ..OfflineRecordState::default()
        };
        assert_eq!(
            offline_record_icon(&state),
            Some((OfflineRecordIcon::CloudOff, HealthLevel::Ok))
        );
    }

    #[test]
    fn a_warning_or_a_failed_sync_raises_the_exclamation_icon() {
        let warning = OfflineRecordState {
            has_user: true,
            health: HealthLevel::Warning,
            ..OfflineRecordState::default()
        };
        assert_eq!(
            offline_record_icon(&warning),
            Some((OfflineRecordIcon::CloudExclamation, HealthLevel::Warning))
        );
        let failed = OfflineRecordState {
            has_user: true,
            health: HealthLevel::Ok,
            sync_failed: true,
            ..OfflineRecordState::default()
        };
        assert_eq!(
            offline_record_icon(&failed),
            Some((OfflineRecordIcon::CloudExclamation, HealthLevel::Error))
        );
    }

    #[test]
    fn a_sync_phase_overrides_the_icon_but_keeps_the_level() {
        for (phase, icon) in [
            (SyncPhase::Syncing, OfflineRecordIcon::CloudSync),
            (SyncPhase::Success, OfflineRecordIcon::CloudCheck),
        ] {
            let state = OfflineRecordState {
                has_user: true,
                health: HealthLevel::Warning,
                phase,
                ..OfflineRecordState::default()
            };
            assert_eq!(
                offline_record_icon(&state),
                Some((icon, HealthLevel::Warning)),
                "{phase:?}"
            );
        }
    }
}

