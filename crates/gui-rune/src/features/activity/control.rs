//! What the toolbar and the cards change.

use chrono::NaiveDate;

use super::model::{now_ms, utc_offset_minutes, Density, Mode};
use super::{journey_load, load};
use crate::activity::{CompanionOrder, Date, View, WindowOverride};
use crate::state::State;

pub fn set_mode(s: &mut State, mode: Mode) {
    if s.features.activity.prefs.mode == mode {
        return;
    }
    s.features.activity.prefs.mode = mode;
    load::write(s, "activityPageMode", mode.key().to_owned());
    load::reload(s, false);
}

pub fn set_range(s: &mut State, range: &'static str) {
    s.features.activity.prefs.range = range;
    s.features.activity.window = None;
    load::write(s, "activityPageRange", range.to_owned());
    load::reload(s, false);
}

pub fn set_order(s: &mut State, order: CompanionOrder) {
    s.features.activity.prefs.order = order;
    let value = match order {
        CompanionOrder::Minutes => "minutes",
        CompanionOrder::Days => "days",
    };
    load::write(s, "activityPageCompanionOrder", value.to_owned());
    load::reload(s, false);
}

pub fn toggle_home(s: &mut State) {
    let show = !s.features.activity.prefs.show_home;
    s.features.activity.prefs.show_home = show;
    load::write(s, "activityPageShowHomeWorld", show.to_string());
}

pub fn set_density(s: &mut State, density: Density) {
    s.features.activity.prefs.density = density;
    load::save_density(s);
}

pub fn toggle_expanded(s: &mut State, key: &'static str) {
    let open = &mut s.features.activity.expanded;
    if !open.remove(key) {
        open.insert(key);
    }
}

/// The loaded window, in the shape the paging arithmetic reads.
pub fn window_view(s: &State) -> Option<View> {
    let view = s.features.activity.view.as_ref()?;
    Some(View {
        range_days: view.range_days,
        window_from_ms: view.window_from_ms,
        window_to_ms: view.window_to_ms,
        utc_offset_minutes: view.utc_offset_minutes,
        first_source_at: Some(view.coverage.first_source_at.clone()),
    })
}

pub fn can_go_back(s: &State) -> bool {
    !s.features.activity.loading
        && window_view(s).is_some_and(|view| crate::activity::can_page_back(&view))
}

pub fn can_go_forward(s: &State) -> bool {
    let slice = &s.features.activity;
    !slice.loading
        && slice.window.is_some()
        && window_view(s).is_some_and(|view| !crate::activity::window_ends_now(&view, now_ms()))
}

pub fn page_window(s: &mut State, forward: bool) {
    let Some(view) = window_view(s) else {
        return;
    };
    let current = s.features.activity.window;
    s.features.activity.window = if forward {
        crate::activity::next_window(&view, current, now_ms())
    } else {
        Some(crate::activity::previous_window(&view, current))
    };
    load::reload(s, false);
}

fn date(day: NaiveDate) -> Date {
    crate::activity::parse_local_date(&day.format("%Y-%m-%d").to_string())
}

/// A custom stretch of days, or back to the named range.
pub fn set_custom(s: &mut State, range: Option<(NaiveDate, NaiveDate)>) {
    s.features.activity.window = range.map(|(from, to)| {
        crate::activity::custom_window(date(from), date(to), utc_offset_minutes())
    });
    load::reload(s, false);
}

/// The chosen custom window as local dates.
pub fn window_dates(s: &State) -> Option<(NaiveDate, NaiveDate)> {
    dates_of(s, s.features.activity.window?)
}

/// The days a named range covers, once it is loaded; none for all of them.
pub fn range_dates(s: &State) -> Option<(NaiveDate, NaiveDate)> {
    let slice = &s.features.activity;
    let view = slice.view.as_ref().filter(|_| !slice.loading && slice.prefs.range != "all")?;
    let window =
        WindowOverride { range_days: view.range_days, window_to_ms: view.window_to_ms, custom: false };
    dates_of(s, window)
}

fn dates_of(s: &State, window: WindowOverride) -> Option<(NaiveDate, NaiveDate)> {
    let offset = s
        .features
        .activity
        .view
        .as_ref()
        .map_or_else(utc_offset_minutes, |view| view.utc_offset_minutes);
    let (from, to) = crate::activity::window_date_range(window, offset);
    let day = |key: &str| NaiveDate::parse_from_str(key, "%Y-%m-%d").ok();
    Some((day(&from)?, day(&to)?))
}

/// A bar of the time chart was pressed: show those days in the journey.
pub fn open_days(s: &mut State, from: &str, to: &str) {
    let day = |key: &str| NaiveDate::parse_from_str(key, "%Y-%m-%d").ok();
    let (Some(from), Some(to)) = (day(from), day(to)) else {
        return;
    };
    s.features.activity.journey.range = Some((from, to));
    set_mode(s, Mode::Journey);
}

pub fn set_journey_range(s: &mut State, range: Option<(NaiveDate, NaiveDate)>) {
    s.features.activity.journey.range = range;
    journey_load::restart_pages(s);
}
