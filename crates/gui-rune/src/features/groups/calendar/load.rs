//! Reading the month, the discovery pages and the calendar's preferences.

use std::collections::HashMap;

use chrono::{Months, NaiveDate};
use serde_json::{Value, json};
use vrcx_0_contracts::{ConfigWriteEntry, resolve_config_key};

use super::{View, model, today};
use crate::features::groups::host::{self, str_of};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

const FEATURED: &str = "groupCalendarShowFeaturedEvents";
const PAGE: u32 = 30;

/// Starts over for another account and reads the month on screen.
pub fn open(s: &mut State) {
    let me = s.store.me().to_owned();
    let calendar = &mut s.features.groups.calendar;
    if calendar.owner != me {
        let generation = calendar.generation + 1;
        let view = calendar.view;
        *calendar = super::Calendar { owner: me, view, generation, ..Default::default() };
    }
    preferences(s);
}

fn preferences(s: &mut State) {
    s.backend.blocking(
        "config_get",
        |host| {
            Ok::<_, String>((
                host.config_bool(FEATURED, false),
                host.config_string("weekStartsOn", "1"),
                host.config_bool("dtHour12", false),
            ))
        },
        |s, result: Result<(bool, String, bool), String>, _| {
            if let Ok((featured, week_start, hour12)) = result {
                let calendar = &mut s.features.groups.calendar;
                calendar.featured = featured;
                calendar.week_start = week_start.trim().parse().ok().filter(|day| *day < 7).unwrap_or(1);
                calendar.hour12 = hour12;
            }
            // The month depends on whether featured events are wanted.
            month(s);
            if s.features.groups.calendar.view == View::Discover {
                discover(s, false);
            }
        },
    );
}

pub fn set_featured(s: &mut State, on: bool) {
    s.features.groups.calendar.featured = on;
    let entry = ConfigWriteEntry { key: resolve_config_key(FEATURED), value: on.to_string() };
    s.backend.blocking(
        "config_set_values",
        move |host| host.config_set_values(vec![entry]),
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
    month(s);
}

pub fn month(s: &mut State) {
    let calendar = &mut s.features.groups.calendar;
    calendar.generation += 1;
    let generation = calendar.generation;
    calendar.load = Load::Loading;
    let input = json!({
        "date": calendar.month().format("%Y-%m-%dT00:00:00Z").to_string(),
        "includeFeatured": calendar.featured,
    });
    s.backend.call(
        "group_calendar",
        move |host| async move {
            let snapshot = host.groups().calendar(host::input(input)?).await.map_err(|e| e.to_string())?;
            serde_json::to_value(snapshot).map_err(|e| e.to_string())
        },
        move |s, result: Result<Value, String>, _| {
            if s.features.groups.calendar.generation != generation {
                return;
            }
            match result {
                Ok(snapshot) => apply(s, snapshot),
                Err(error) => {
                    s.features.groups.calendar.load = Load::Failed(format!(
                        "{}: {error}",
                        i18n::display("host.tools_dialogs.toast.failed_to_load_group_events")
                    ));
                }
            }
        },
    );
}

pub fn apply(s: &mut State, mut snapshot: Value) {
    let calendar = &mut s.features.groups.calendar;
    calendar.following = host::strings(&snapshot["followingEventIds"]).into_iter().collect();
    let names: HashMap<String, Value> =
        serde_json::from_value(snapshot["groupNames"].take()).unwrap_or_default();
    calendar.names.extend(names.into_iter().filter_map(|(id, name)| Some((id, name.as_str()?.to_owned()))));
    let profiles: HashMap<String, Value> =
        serde_json::from_value(snapshot["groupProfiles"].take()).unwrap_or_default();
    calendar.profiles.extend(profiles);
    calendar.events = host::list(snapshot["events"].take(), "events");
    calendar.load = Load::Ready;
}

/// Moves to another month, keeping the selected day only within its own month.
pub fn show_month(s: &mut State, date: NaiveDate) {
    let calendar = &mut s.features.groups.calendar;
    let before = calendar.month();
    calendar.selected = date;
    if calendar.month() != before {
        calendar.events.clear();
        month(s);
    }
}

pub fn step_month(s: &mut State, forward: bool) {
    let month = s.features.groups.calendar.month();
    let next = if forward {
        month.checked_add_months(Months::new(1))
    } else {
        month.checked_sub_months(Months::new(1))
    };
    if let Some(next) = next {
        show_month(s, next);
    }
}

pub fn go_today(s: &mut State) {
    show_month(s, today());
}

/// What the discovery pages are asked for.
pub fn discover_params(discover: &super::Discover, append: bool) -> Value {
    let mut params = json!({
        "scope": if discover.live { "live" } else { "upcoming" },
        "n": PAGE,
    });
    if !discover.live {
        params["upcomingSort"] = json!(if discover.by_follows {
            "follows_descending"
        } else {
            "startTime_ascending"
        });
    }
    if discover.linked_only {
        params["requireLinkedInstance"] = json!(true);
    }
    if append && !discover.cursor.is_empty() {
        params["nextCursor"] = json!(discover.cursor);
    }
    params
}

pub fn discover(s: &mut State, append: bool) {
    let discover = &mut s.features.groups.calendar.discover;
    if append && (discover.cursor.is_empty() || discover.load == Load::Loading) {
        return;
    }
    if !append {
        discover.generation += 1;
        discover.events.clear();
        discover.cursor.clear();
    }
    let generation = discover.generation;
    discover.load = Load::Loading;
    let params = discover_params(discover, append);
    s.backend.call(
        "app__vrchat_tools_discover_calendars_get",
        move |host| async move {
            host::unwrap(host.vrchat_remote().discover_calendars(host::input(params)?).await)
        },
        move |s, result: Result<Value, String>, _| {
            if s.features.groups.calendar.discover.generation != generation {
                return;
            }
            match result {
                Ok(body) => apply_discover(s, body),
                Err(error) => {
                    let discover = &mut s.features.groups.calendar.discover;
                    if discover.events.is_empty() {
                        discover.load = Load::Failed(error);
                    } else {
                        discover.load = Load::Ready;
                        s.ui.toasts.error(error);
                    }
                }
            }
        },
    );
}

pub fn apply_discover(s: &mut State, body: Value) {
    let calendar = &mut s.features.groups.calendar;
    calendar.discover.cursor = str_of(&body, "nextCursor").to_owned();
    let rows = host::list(body, "results");
    for event in &rows {
        if event["userInterest"]["isFollowing"] == true {
            calendar.following.insert(model::id(event).to_owned());
        }
        let group = model::group_id(event);
        let name = str_of(event, "ownerName");
        if !group.is_empty() && !name.is_empty() {
            calendar.names.entry(group.to_owned()).or_insert_with(|| name.to_owned());
            calendar
                .profiles
                .entry(group.to_owned())
                .or_insert_with(|| json!({ "name": name, "iconUrl": event["ownerIconUrl"] }));
        }
    }
    calendar.discover.events.extend(rows);
    calendar.discover.load = Load::Ready;
}

pub fn set_view(s: &mut State, view: View) {
    s.features.groups.calendar.view = view;
    if view == View::Discover && s.features.groups.calendar.discover.load == Load::Idle {
        discover(s, false);
    }
}
