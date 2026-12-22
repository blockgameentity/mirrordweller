//! What the activity tab holds, and the two local queries that fill it.

use serde_json::{Value, json};

use super::host::{input, json as to_json, load};
use super::load::is_me;
use super::prefs;
use crate::state::State;
use crate::store::Load;

pub(super) const PERIODS: [&str; 6] = ["all", "365", "180", "90", "30", "7"];

#[derive(Debug, Clone, Default)]
pub(super) struct Activity {
    pub load: Load,
    pub view: Value,
    pub overlap_load: Load,
    pub overlap: Value,
    /// The cell pressed last, as `day * 24 + hour`.
    pub picked: Option<usize>,
    /// Bumped by every query, so a slower older period is dropped.
    pub sequence: u64,
    /// How often the chart was right-clicked.
    pub pokes: u32,
}

/// Minutes east of UTC.
fn offset_minutes() -> i32 {
    chrono::Local::now().offset().local_minus_utc() / 60
}

pub(super) fn open(s: &mut State) {
    if s.features.profile.activity.load == Load::Idle {
        fetch(s, false);
    }
}

/// Your own overlap with yourself says nothing, so only others get one.
pub(super) fn fetch(s: &mut State, force: bool) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let own = is_me(s);
    let target = s.features.profile.id.clone();
    let range = s.features.profile.prefs.period.parse::<i64>().unwrap_or(0);
    let now = chrono::Utc::now().timestamp_millis();
    let activity = &mut s.features.profile.activity;
    activity.sequence += 1;
    activity.load = Load::Loading;
    let sequence = activity.sequence;
    let query = json!({
        "ownerUserId": me, "targetUserId": target, "isSelf": own, "rangeDays": range,
        "utcOffsetMinutes": offset_minutes(), "nowMs": now, "forceRefresh": force,
    });
    load(
        s,
        "app__activity_view",
        move |host| async move {
            let query = input(query)?;
            to_json(host.local_data().activity_view(query))
        },
        move |s, result, _tx| {
            let activity = &mut s.features.profile.activity;
            if activity.sequence != sequence {
                return;
            }
            match result {
                Ok(view) => {
                    activity.view = view;
                    activity.load = Load::Ready;
                }
                Err(error) => activity.load = Load::Failed(error),
            }
        },
    );
    if !own {
        overlap(s, force);
    }
}

pub(super) fn overlap(s: &mut State, force: bool) {
    let me = s.store.me().to_owned();
    let p = &s.features.profile;
    let target = p.id.clone();
    let range = p.prefs.period.parse::<i64>().unwrap_or(0);
    let exclude = p.prefs.exclude_on;
    let (start, end) = (p.prefs.exclude_start, p.prefs.exclude_end);
    let sequence = p.activity.sequence;
    let now = chrono::Utc::now().timestamp_millis();
    s.features.profile.activity.overlap_load = Load::Loading;
    let query = json!({
        "ownerUserId": me, "currentUserId": me, "targetUserId": target, "rangeDays": range,
        "utcOffsetMinutes": offset_minutes(), "nowMs": now, "forceRefresh": force,
        "excludeStartHour": exclude.then_some(start), "excludeEndHour": exclude.then_some(end),
    });
    load(
        s,
        "app__activity_overlap_view",
        move |host| async move {
            let query = input(query)?;
            to_json(host.local_data().activity_overlap_view(query))
        },
        move |s, result, _tx| {
            let activity = &mut s.features.profile.activity;
            if activity.sequence != sequence {
                return;
            }
            match result {
                Ok(view) => {
                    activity.overlap = view;
                    activity.overlap_load = Load::Ready;
                }
                Err(error) => activity.overlap_load = Load::Failed(error),
            }
        },
    );
}

pub(super) fn set_period(s: &mut State, period: &'static str) {
    s.features.profile.prefs.period = period.to_owned();
    prefs::save(s, "activityFriendPeriodDays", period.to_owned());
    fetch(s, false);
}

pub(super) fn set_exclude(s: &mut State, on: bool, start: i32, end: i32) {
    let p = &mut s.features.profile.prefs;
    p.exclude_on = on;
    p.exclude_start = start;
    p.exclude_end = end;
    prefs::save(s, "overlapExcludeEnabled", on.to_string());
    prefs::save(s, "overlapExcludeStart", start.to_string());
    prefs::save(s, "overlapExcludeEnd", end.to_string());
    overlap(s, false);
}
