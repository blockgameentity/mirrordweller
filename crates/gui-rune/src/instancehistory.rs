//! Instance-history date ranges, ported 1:1 from
//! `src/features/instance-history/instanceHistoryDateRange.ts`.

use crate::activity::{Date, date_key_at};

/// `INSTANCE_HISTORY_DEFAULT_DAYS`.
pub const DEFAULT_DAYS: i64 = 30;
const DAY_MS: i64 = 86_400_000;

/// A `DateTimeRangeValue`, in epoch milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Range {
    pub from: Option<i64>,
    pub to: Option<i64>,
}

/// Where the range came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    None,
    Default,
    Unbounded,
    User,
}

/// `InstanceHistoryDateRangeState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub range: Range,
    pub source: Source,
}

/// `emptyInstanceHistoryDateRange`.
#[must_use]
pub fn empty_range() -> Range {
    Range {
        from: None,
        to: None,
    }
}

/// `isEmptyInstanceHistoryDateRange`: both ends absent.
#[must_use]
pub fn is_empty(range: Range) -> bool {
    range.from.is_none() && range.to.is_none()
}

/// `buildDefaultInstanceHistoryDateRange`: the last 30 days ending now.
#[must_use]
pub fn default_range(now_ms: i64) -> Range {
    Range {
        from: Some(now_ms - DEFAULT_DAYS * DAY_MS),
        to: Some(now_ms),
    }
}

/// `buildLocalDayInstanceHistoryDateRange`: the local day named by `day_key`,
/// or an empty range when the key is not a valid date.
#[must_use]
pub fn local_day_range(day_key: &str, offset_minutes: i64) -> Range {
    let mut parts = day_key.split('-');
    let number = |value: Option<&str>| -> Option<i64> {
        let value = value?.trim();
        if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        value.parse().ok()
    };
    let (Some(year), Some(month), Some(day)) = (number(parts.next()), number(parts.next()), number(parts.next())) else {
        return empty_range();
    };
    let date = Date {
        year,
        month0: month - 1,
        day,
    };
    // `from.getFullYear() !== yearValue` guards against overflow such as
    // 2024-02-31 rolling into March.
    let round_trip = date_key_at(date_ms(date) - offset_minutes * 60_000, offset_minutes);
    let expected = format!("{year:04}-{month:02}-{day:02}");
    if round_trip != expected {
        return empty_range();
    }
    let from = date_ms(date);
    let next = Date {
        year,
        month0: month - 1,
        day: day + 1,
    };
    Range {
        from: Some(from),
        to: Some(date_ms(next) - 1),
    }
}

/// Local midnight of `date`, in epoch milliseconds.
fn date_ms(date: Date) -> i64 {
    // Reuse the civil-date maths from the activity window code.
    days_from_civil(date.year, date.month0 + 1, date.day) * DAY_MS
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

/// `resolveClearedInstanceHistoryDateRange`.
#[must_use]
pub fn cleared_range(is_day_mode: bool, is_self_scope: bool, now_ms: i64) -> State {
    if is_day_mode {
        return State {
            range: empty_range(),
            source: Source::None,
        };
    }
    if is_self_scope {
        return State {
            range: default_range(now_ms),
            source: Source::Default,
        };
    }
    State {
        range: empty_range(),
        source: Source::Unbounded,
    }
}

/// `resolveScopedInstanceHistoryDateRange`.
#[must_use]
pub fn scoped_range(
    is_day_mode: bool,
    is_self_scope: bool,
    state: State,
    now_ms: i64,
) -> State {
    if is_day_mode || state.source == Source::User {
        return state;
    }
    if is_self_scope {
        if state.source == Source::Default {
            return state;
        }
        return State {
            range: default_range(now_ms),
            source: Source::Default,
        };
    }
    if state.source == Source::Unbounded {
        return state;
    }
    State {
        range: empty_range(),
        source: Source::Unbounded,
    }
}

/// `refreshDefaultInstanceHistoryDateRange`: only a `default` state moves.
#[must_use]
pub fn refresh_default(state: State, now_ms: i64) -> State {
    if state.source != Source::Default {
        return state;
    }
    State {
        range: default_range(now_ms),
        source: Source::Default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: i64 = 1_709_640_000_000;
    const MARCH_6: i64 = 1_709_683_200_000;

    #[test]
    fn an_empty_range_has_no_ends() {
        assert!(is_empty(empty_range()));
        assert!(!is_empty(Range { from: Some(1), to: None }));
        assert!(!is_empty(Range { from: None, to: Some(1) }));
    }

    #[test]
    fn the_default_range_is_thirty_days_back() {
        let range = default_range(NOON);
        assert_eq!(range.to, Some(NOON));
        assert_eq!(range.from, Some(NOON - 30 * DAY_MS));
        assert!(!is_empty(range));
    }

    #[test]
    fn a_local_day_spans_midnight_to_midnight() {
        let range = local_day_range("2024-03-05", 0);
        assert_eq!(range.from, Some(1_709_596_800_000));
        // The day ends one millisecond before the 6th.
        assert_eq!(range.to, Some(MARCH_6 - 1));
    }

    #[test]
    fn a_leap_day_is_a_real_day() {
        let range = local_day_range("2024-02-29", 0);
        assert!(range.from.is_some());
        let next = local_day_range("2024-03-01", 0);
        assert_eq!(range.to.map(|to| to + 1), next.from);
    }

    #[test]
    fn invalid_day_keys_yield_an_empty_range() {
        for key in ["", "nope", "2024-13-01", "2024-02-31", "2024-02", "2024-00-01", "2024-01-00"] {
            assert!(is_empty(local_day_range(key, 0)), "{key}");
        }
    }

    #[test]
    fn clearing_a_day_scoped_range_keeps_it_empty() {
        let state = cleared_range(true, true, NOON);
        assert_eq!(state.source, Source::None);
        assert!(is_empty(state.range));
        // Time mode with self scope defaults to 30 days.
        let state = cleared_range(false, true, NOON);
        assert_eq!(state.source, Source::Default);
        assert_eq!(state.range.to, Some(NOON));
        // Otherwise the range is unbounded.
        let state = cleared_range(false, false, NOON);
        assert_eq!(state.source, Source::Unbounded);
        assert!(is_empty(state.range));
    }

    #[test]
    fn scoping_respects_the_source() {
        let user = State {
            range: empty_range(),
            source: Source::User,
        };
        // A user range and day mode are left alone.
        assert_eq!(scoped_range(true, true, user, NOON), user);
        assert_eq!(scoped_range(false, false, user, NOON), user);

        // A non-default state becomes the default for self scope.
        let unbounded = State {
            range: empty_range(),
            source: Source::Unbounded,
        };
        let scoped = scoped_range(false, true, unbounded, NOON);
        assert_eq!(scoped.source, Source::Default);
        assert_eq!(scoped.range.to, Some(NOON));
        // A default state is returned unchanged.
        let default_state = cleared_range(false, true, NOON);
        assert_eq!(scoped_range(false, true, default_state, NOON), default_state);

        // For someone else's scope, anything but unbounded becomes unbounded.
        let default_state = cleared_range(false, true, NOON);
        let scoped = scoped_range(false, false, default_state, NOON);
        assert_eq!(scoped.source, Source::Unbounded);
        assert!(is_empty(scoped.range));
        assert_eq!(scoped_range(false, false, unbounded, NOON), unbounded);
    }

    #[test]
    fn only_default_ranges_refresh() {
        let state = cleared_range(false, true, NOON);
        let refreshed = refresh_default(state, MARCH_6);
        assert_eq!(refreshed.range.to, Some(MARCH_6));
        assert_eq!(refreshed.source, Source::Default);
        // Other sources are returned untouched.
        for source in [Source::None, Source::Unbounded, Source::User] {
            let state = State { range: empty_range(), source };
            assert_eq!(refresh_default(state, MARCH_6), state);
        }
    }

}
