//! The status bar's value formatters and the now-playing progress line, ported
//! from `src/components/layout/status-bar/StatusBarFooterParts.tsx`.

/// `StatusBarNowPlaying`, the fields `NowPlayingProgress` reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NowPlaying {
    pub length: Option<f64>,
    pub paused: bool,
    pub position: Option<f64>,
    /// The ISO timestamp playback started at, if it did.
    pub started_at: Option<String>,
}

/// The `title / length` text of the progress line.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub elapsed_ms: f64,
    pub length_ms: f64,
}

impl Progress {
    /// `"{elapsed} / {length}"` with the caller's formatter, which is what the
    /// component renders.
    #[must_use]
    pub fn label(&self, formatter: impl Fn(f64) -> String) -> String {
        format!("{} / {}", formatter(self.elapsed_ms), formatter(self.length_ms))
    }
}

/// `DurationValue`: `-` unless the timer is active with a start in the past,
/// otherwise the elapsed time through the caller's formatter.
#[must_use]
pub fn duration_value(
    active: bool,
    start_at_ms: f64,
    now_ms: f64,
    formatter: impl Fn(f64) -> String,
) -> String {
    if !active || !start_at_ms.is_finite() || start_at_ms <= 0.0 {
        return "-".to_owned();
    }
    formatter(now_ms - start_at_ms)
}

/// `AppUptimeValue`: the uptime through the formatter. Unlike a duration it is
/// always shown, so a start of zero simply measures from zero.
#[must_use]
pub fn app_uptime_value(started_at_ms: f64, now_ms: f64, formatter: impl Fn(f64) -> String) -> String {
    formatter(now_ms - started_at_ms)
}

/// `NowPlayingProgress`: no progress line without a positive length, and the
/// elapsed seconds are clamped to `0..=length`. A paused track or one with no
/// start contributes no running time, only its stored position.
#[must_use]
pub fn now_playing_progress(now_playing: &NowPlaying, now_ms: f64) -> Option<Progress> {
    let length_seconds = now_playing.length.unwrap_or(0.0);
    if length_seconds <= 0.0 {
        return None;
    }
    let running = !now_playing.paused && now_playing.started_at.is_some();
    let elapsed_seconds = if running {
        let started_at_ms = now_playing
            .started_at
            .as_deref()
            .and_then(crate::iso::parse_millis)
            .map(|value| value as f64);
        let played = started_at_ms.map_or(0.0, |start| ((now_ms - start) / 1000.0).floor());
        (now_playing.position.unwrap_or(0.0) + played)
            .max(0.0)
            .min(length_seconds)
    } else {
        now_playing.position.unwrap_or(0.0).max(0.0).min(length_seconds)
    };
    Some(Progress {
        elapsed_ms: elapsed_seconds * 1000.0,
        length_ms: length_seconds * 1000.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(ms: f64) -> String {
        format!("{}:{:02}", (ms / 1000.0) as i64 / 60, (ms / 1000.0) as i64 % 60)
    }

    #[test]
    fn an_inactive_or_unstarted_timer_reads_as_a_dash() {
        assert_eq!(duration_value(false, 1000.0, 2000.0, seconds), "-");
        assert_eq!(duration_value(true, 0.0, 2000.0, seconds), "-");
        assert_eq!(duration_value(true, -5.0, 2000.0, seconds), "-");
        assert_eq!(duration_value(true, f64::NAN, 2000.0, seconds), "-");
        assert_eq!(duration_value(true, 1000.0, 61_000.0, seconds), "1:00");
    }

    #[test]
    fn the_uptime_is_always_shown() {
        assert_eq!(app_uptime_value(0.0, 5000.0, seconds), "0:05");
        assert_eq!(app_uptime_value(1000.0, 1000.0, seconds), "0:00");
    }

    #[test]
    fn no_progress_line_without_a_positive_length() {
        assert_eq!(now_playing_progress(&NowPlaying::default(), 0.0), None);
        assert_eq!(
            now_playing_progress(
                &NowPlaying {
                    length: Some(0.0),
                    ..NowPlaying::default()
                },
                0.0
            ),
            None
        );
    }

    #[test]
    fn a_paused_track_reports_only_its_stored_position() {
        let now_playing = NowPlaying {
            length: Some(200.0),
            paused: true,
            position: Some(30.0),
            started_at: Some("2024-01-01T00:00:00Z".to_owned()),
        };
        let progress = now_playing_progress(&now_playing, 60_000.0).expect("has a length");
        assert_eq!(progress.elapsed_ms, 30_000.0);
        assert_eq!(progress.length_ms, 200_000.0);
        assert_eq!(progress.label(seconds), "0:30 / 3:20");
    }

    #[test]
    fn running_time_is_added_to_the_position_and_clamped_to_the_length() {
        let now_playing = NowPlaying {
            length: Some(60.0),
            paused: false,
            position: Some(10.0),
            started_at: Some("2024-01-01T00:00:00Z".to_owned()),
        };
        // 5 real seconds after the recorded start line up with the epoch here.
        let progress = now_playing_progress(&now_playing, 65_000.0).expect("has a length");
        assert_eq!(progress.elapsed_ms, 60_000.0, "clamped to the length");
        // A position already past the end clamps too.
        let behind = NowPlaying {
            position: Some(999.0),
            ..now_playing.clone()
        };
        assert_eq!(
            now_playing_progress(&behind, 0.0).expect("has a length").elapsed_ms,
            60_000.0
        );
    }
}

