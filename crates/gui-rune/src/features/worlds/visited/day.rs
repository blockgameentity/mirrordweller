//! One day: which instances, for how long, and with whom.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;

use super::super::util;
use crate::location::parse_location;
use crate::store::Load;

/// The bar chart's thickness, as React stores it.
pub const BAR_KEY: &str = "VRCX_0_InstanceActivityBarWidth";
pub const SOLO_KEY: &str = "VRCX_InstanceActivitySoloInstanceVisible";
pub const NO_FRIEND_KEY: &str = "VRCX_InstanceActivityNoFriendInstanceVisible";
pub const COLLAPSED_KEY: &str = "VRCX_InstanceActivityChartCollapsed";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub bar_width: f32,
    pub solo: bool,
    pub no_friend: bool,
    pub collapsed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { bar_width: 25.0, solo: true, no_friend: true, collapsed: false }
    }
}

/// A stay the game log recorded, for anyone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Activity {
    pub user_id: String,
    pub location: String,
    pub left_ms: i64,
    pub time: i64,
}

impl Activity {
    pub fn joined_ms(&self) -> i64 {
        (self.left_ms - self.time).max(0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Day {
    pub selected: Option<NaiveDate>,
    /// Days with activity, latest first.
    pub days: Vec<NaiveDate>,
    pub days_load: Load,
    pub rows: Vec<Activity>,
    pub worlds: HashMap<String, String>,
    pub load: Load,
    pub generation: u64,
    pub settings: Settings,
    /// The month the calendar shows.
    pub month: NaiveDate,
}

/// One bar: a stay cut to the day.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub location: String,
    pub world_name: String,
    pub joined_ms: i64,
    pub left_ms: i64,
    pub from_ms: i64,
    pub shown_ms: i64,
}

fn day_end(day: NaiveDate) -> i64 {
    day.succ_opt().map_or(i64::MAX, util::day_start) - 1
}

/// The target's own stays of the day, in order of arrival.
pub fn bars(rows: &[Activity], day: NaiveDate, user: &str, worlds: &HashMap<String, String>) -> Vec<Bar> {
    let (start, end) = (util::day_start(day), day_end(day));
    let mut bars: Vec<Bar> = rows
        .iter()
        .filter(|row| row.user_id == user)
        .filter(|row| {
            let location = row.location.trim();
            !location.is_empty() && !parse_location(location).is_traveling
        })
        .map(|row| {
            let from = row.joined_ms().max(start);
            Bar {
                location: row.location.clone(),
                world_name: worlds
                    .get(&parse_location(&row.location).world_id)
                    .cloned()
                    .unwrap_or_default(),
                joined_ms: row.joined_ms(),
                left_ms: row.left_ms,
                from_ms: from,
                shown_ms: (row.left_ms.min(end) - from).max(0),
            }
        })
        .collect();
    bars.sort_by_key(|bar| bar.joined_ms);
    bars
}

fn overlap(a: &Activity, b: &Activity) -> bool {
    !(a.left_ms < b.joined_ms() || b.left_ms < a.joined_ms())
}

/// Leaves out the bars of instances the two "show" switches hide. A visit to
/// the same place at another time is judged by itself.
pub fn visible(
    bars: Vec<Bar>,
    rows: &[Activity],
    user: &str,
    friends: &HashSet<String>,
    settings: Settings,
) -> Vec<Bar> {
    if settings.solo && settings.no_friend {
        return bars;
    }
    bars.into_iter()
        .filter(|bar| {
            let here: Vec<&Activity> =
                rows.iter().filter(|row| row.location == bar.location).collect();
            // Everyone linked to this stay through overlapping own stays.
            let Some(own) = here
                .iter()
                .position(|row| row.user_id == user && row.joined_ms() == bar.joined_ms)
            else {
                return true;
            };
            let mine = here.iter().filter(|row| row.user_id == user).count();
            let mut group = vec![own];
            if mine <= 1 {
                group = (0..here.len()).collect();
            } else {
                let mut next = 0;
                while next < group.len() {
                    let from = group[next];
                    for other in 0..here.len() {
                        if !group.contains(&other) && overlap(here[from], here[other]) {
                            group.push(other);
                        }
                    }
                    next += 1;
                }
            }
            if !settings.solo && group.len() <= 1 {
                return false;
            }
            let friend = group.iter().any(|&i| {
                here[i].user_id != user && friends.contains(&here[i].user_id)
            });
            settings.no_friend || group.len() <= 1 || friend
        })
        .collect()
}

/// The time axis: the stays with half an hour around them, on whole hours, and
/// a tick interval that gives at most eight.
pub fn axis(bars: &[Bar], day: NaiveDate) -> (i64, i64, i64) {
    const MINUTE: i64 = 60_000;
    const HOUR: i64 = 60 * MINUTE;
    let (start, end) = (util::day_start(day), day_end(day) + 1);
    let first = bars.iter().map(|b| b.from_ms).min();
    let last = bars.iter().map(|b| b.from_ms + b.shown_ms).max();
    let (Some(first), Some(last)) = (first, last) else {
        return (start, end, 3 * HOUR);
    };
    if last <= first {
        return (start, end, 3 * HOUR);
    }
    let mut from = (start + (first - 30 * MINUTE - start).div_euclid(HOUR) * HOUR).max(start);
    let mut to = (start + (last + 30 * MINUTE - start + HOUR - 1).div_euclid(HOUR) * HOUR).min(end);
    if to - from < HOUR {
        to = (from + HOUR).min(end);
        from = (to - HOUR).max(start);
    }
    let step = [30 * MINUTE, HOUR, 2 * HOUR, 3 * HOUR, 6 * HOUR]
        .into_iter()
        .find(|step| (to - from) / step <= 8)
        .unwrap_or(3 * HOUR);
    (from, to, step)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 3, 5).unwrap_or_default()
    }

    fn stay(user: &str, location: &str, from_min: i64, to_min: i64) -> Activity {
        let at = util::day_start(day());
        Activity {
            user_id: user.to_owned(),
            location: location.to_owned(),
            left_ms: at + to_min * 60_000,
            time: (to_min - from_min) * 60_000,
        }
    }

    #[test]
    fn the_show_switches_hide_lonely_and_friendless_instances() {
        let rows = [
            stay("me", "wrld_a:1", 10, 20),
            stay("me", "wrld_b:1", 30, 40),
            stay("x", "wrld_b:1", 30, 40),
            stay("me", "wrld_c:1", 50, 60),
            stay("pal", "wrld_c:1", 55, 60),
        ];
        let friends = HashSet::from(["pal".to_owned()]);
        let all = bars(&rows, day(), "me", &HashMap::new());
        let places = |settings| {
            visible(all.clone(), &rows, "me", &friends, settings)
                .into_iter()
                .map(|bar| bar.location)
                .collect::<Vec<_>>()
        };
        assert_eq!(places(Settings::default()).len(), 3);
        let no_solo = Settings { solo: false, ..Settings::default() };
        assert_eq!(places(no_solo), ["wrld_b:1", "wrld_c:1"]);
        let friends_only = Settings { no_friend: false, ..Settings::default() };
        assert_eq!(places(friends_only), ["wrld_a:1", "wrld_c:1"]);
    }

    #[test]
    fn stays_are_cut_to_the_day_and_the_axis_hugs_them() {
        let rows = [stay("me", "wrld_a:1", -60, 90)];
        let bars = bars(&rows, day(), "me", &HashMap::new());
        assert_eq!(bars[0].shown_ms, 90 * 60_000);
        let (from, to, _) = axis(&bars, day());
        assert_eq!(from, util::day_start(day()));
        assert_eq!(to, util::day_start(day()) + 2 * 3_600_000);
    }
}
