use super::*;

/// `ActivityPeriodDirection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    More,
    Less,
    Same,
}

/// `periodDirection`.
#[must_use]
pub fn period_direction(current: i64, previous: i64) -> Direction {
    if current == previous {
        return Direction::Same;
    }
    if current > previous {
        Direction::More
    } else {
        Direction::Less
    }
}

/// `averageMinutesPerDay`: rounded, zero for an empty window.
#[must_use]
pub fn average_minutes_per_day(total_minutes: i64, window_days: i64) -> i64 {
    if window_days > 0 {
        round_div(total_minutes, window_days)
    } else {
        0
    }
}

/// `Math.round(a / b)` for positive `b`: half away from zero.
pub(super) fn round_div(numerator: i64, denominator: i64) -> i64 {
    if denominator == 0 {
        return 0;
    }
    let doubled = numerator * 2;
    if (doubled >= 0) == (denominator > 0) {
        (doubled + denominator).div_euclid(denominator * 2)
    } else {
        (doubled - denominator).div_euclid(denominator * 2)
    }
}

/// `accessShare`: the percentage, rounded, and zero without a total.
#[must_use]
pub fn access_share(minutes: i64, total_minutes: i64) -> i64 {
    if total_minutes > 0 {
        round_div(minutes * 100, total_minutes)
    } else {
        0
    }
}

/// `hasAnyActivity`.
#[must_use]
pub fn has_any_activity(view: Option<&View>, total_minutes: Option<i64>) -> bool {
    view.is_some() && total_minutes.unwrap_or(0) > 0
}

/// `accessBucketLabelKey`.
#[must_use]
pub fn access_bucket_label_key(access: &str) -> String {
    format!("view.activity.access.{access}")
}

/// `ActivityPageAccessSlice`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessSlice {
    pub access: String,
    pub minutes: i64,
}

/// `visibleAccessSlices`: drops buckets below one percent of the total.
#[must_use]
pub fn visible_access_slices(slices: &[AccessSlice]) -> Vec<AccessSlice> {
    let total: i64 = slices.iter().map(|slice| slice.minutes).sum();
    slices
        .iter()
        .filter(|slice| access_share(slice.minutes, total) >= i64::from(MIN_ACCESS_SHARE_PERCENT))
        .cloned()
        .collect()
}

/// `normalizeHeatmapBuckets`: each value's percentile among the positive ones.
#[must_use]
pub fn normalize_heatmap_buckets(raw: &[i64]) -> Vec<f64> {
    let mut active: Vec<i64> = raw.iter().copied().filter(|value| *value > 0).collect();
    active.sort_unstable();
    if active.is_empty() {
        return raw.iter().map(|_| 0.0).collect();
    }
    raw.iter()
        .map(|value| {
            if *value <= 0 {
                return 0.0;
            }
            let rank = active.iter().filter(|sample| **sample <= *value).count();
            rank as f64 / active.len() as f64
        })
        .collect()
}

/// The number of heatmap samples: seven days of twenty-four hours.
#[must_use]
pub const fn hours_len() -> usize {
    HOURS_PER_DAY * 7
}

/// `hourTotals`: the sum of each hour across the seven days.
#[must_use]
pub fn hour_totals(raw: &[i64]) -> Vec<i64> {
    let mut totals = vec![0; HOURS_PER_DAY];
    if raw.len() < 7 * HOURS_PER_DAY {
        return totals;
    }
    for day in 0..7 {
        for hour in 0..HOURS_PER_DAY {
            totals[hour] += raw[day * HOURS_PER_DAY + hour];
        }
    }
    totals
}

/// `peakHour`: the busiest hour, or `None` when nothing is positive.
#[must_use]
pub fn peak_hour(raw: &[i64]) -> Option<usize> {
    let totals = hour_totals(raw);
    let mut best: Option<(usize, i64)> = None;
    for (hour, total) in totals.iter().enumerate() {
        if *total > best.map_or(0, |(_, value)| value) {
            best = Some((hour, *total));
        }
    }
    best.map(|(hour, _)| hour)
}

/// `lateNightShare`: the percentage spent between midnight and 06:00.
#[must_use]
pub fn late_night_share(raw: &[i64]) -> i64 {
    if raw.len() < 7 * HOURS_PER_DAY {
        return 0;
    }
    let mut late = 0;
    let mut total = 0;
    for day in 0..7 {
        for hour in 0..HOURS_PER_DAY {
            let value = raw[day * HOURS_PER_DAY + hour];
            total += value;
            if LATE_NIGHT_HOURS.contains(&hour) {
                late += value;
            }
        }
    }
    if total > 0 {
        round_div(late * 100, total)
    } else {
        0
    }
}

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
