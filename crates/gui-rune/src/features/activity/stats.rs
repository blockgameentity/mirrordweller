//! Sums over the hour-by-weekday buckets, and a few shares.

pub const HOURS: usize = 24;

/// Minutes per hour of the day, over the whole week.
pub fn hour_totals(buckets: &[f64]) -> [f64; HOURS] {
    let mut totals = [0.0; HOURS];
    if buckets.len() < 7 * HOURS {
        return totals;
    }
    for (slot, value) in buckets.iter().take(7 * HOURS).enumerate() {
        totals[slot % HOURS] += value;
    }
    totals
}

/// The busiest hour, the earliest of equals.
pub fn peak_hour(buckets: &[f64]) -> Option<usize> {
    let totals = hour_totals(buckets);
    let mut best = None;
    let mut most = 0.0;
    for (hour, total) in totals.iter().enumerate() {
        if *total > most {
            most = *total;
            best = Some(hour);
        }
    }
    best
}

/// The share of play between midnight and six, in percent.
pub fn late_night_percent(buckets: &[f64]) -> u32 {
    let totals = hour_totals(buckets);
    let all: f64 = totals.iter().sum();
    if all <= 0.0 {
        return 0;
    }
    let late: f64 = totals[..6].iter().sum();
    (late / all * 100.0).round() as u32
}

/// Each cell's rank among the busy ones, `0..=1`, so one long night does not
/// wash out the rest.
pub fn normalized(buckets: &[f64]) -> Vec<f64> {
    let mut active: Vec<f64> = buckets.iter().copied().filter(|v| *v > 0.0).collect();
    active.sort_by(f64::total_cmp);
    buckets
        .iter()
        .map(|value| {
            if *value <= 0.0 {
                return 0.0;
            }
            let rank = active.partition_point(|sample| sample <= value);
            rank as f64 / active.len() as f64
        })
        .collect()
}

/// `part` of `whole` in whole percent.
pub fn percent(part: i64, whole: i64) -> i64 {
    if whole <= 0 {
        return 0;
    }
    (part as f64 / whole as f64 * 100.0).round() as i64
}
