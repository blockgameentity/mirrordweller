//! What the Visited page asks the database for.

use std::collections::HashMap;

use chrono::NaiveDate;
use serde_json::{Value, json};
use vrcx_0_application_game::InstanceHistoryQueryInput;

use super::super::dates::{Range, Span};
use super::super::util;
use super::day::{self, Activity, Settings};
use super::model::{self, Visit};
use crate::backend::Host;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::store::Load;

/// The page became visible.
pub fn open(s: &mut State) {
    load_settings(s);
    let page = &mut s.features.worlds.visited;
    let own = page.user_id.is_empty();
    page.scope_range(own, super::now_ms());
    page.refresh_range(super::now_ms());
    load(s);
}

/// Reloads whatever the current mode shows.
pub fn load(s: &mut State) {
    let me = s.store.me().to_owned();
    let page = &mut s.features.worlds.visited;
    let target = page.target(&me);
    if target.is_empty() {
        return;
    }
    page.generation += 1;
    page.details = None;
    page.rows.clear();
    if page.day_mode {
        page.load = Load::Ready;
        load_days(s, target);
    } else {
        let range = page.range;
        load_rows(s, target, range);
    }
}

fn visits(host: &Host, user_id: String, range: Range) -> Result<Vec<Visit>, String> {
    let (date_from, date_to) = range.iso();
    Ok(host
        .local_data()
        .instance_history_query(InstanceHistoryQueryInput {
            user_id,
            date_from,
            date_to,
            ..InstanceHistoryQueryInput::default()
        })
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|row| Visit {
            created_at: row.created_at,
            location: row.location,
            time: row.time,
            world_name: row.world_name,
            group_name: row.group_name,
            events: row.events,
            last_ts: row.last_ts,
        })
        .collect())
}

fn load_rows(s: &mut State, target: String, range: Range) {
    let page = &mut s.features.worlds.visited;
    page.load = Load::Loading;
    let generation = page.generation;
    s.backend.blocking(
        "app__game_log_instance_history",
        move |host| visits(host, target, range),
        move |s, result, _tx| {
            let page = &mut s.features.worlds.visited;
            if page.generation != generation {
                return;
            }
            match result {
                Ok(rows) => {
                    page.rows = rows;
                    page.load = Load::Ready;
                    let ids = unnamed(&page.rows);
                    resolve_worlds(s, ids);
                }
                Err(error) => page.load = Load::Failed(error),
            }
        },
    );
}

/// The days there is something to show for. Without recorded activity, the days
/// of the history stand in.
fn load_days(s: &mut State, target: String) {
    let page = &mut s.features.worlds.visited;
    page.day.days_load = Load::Loading;
    page.day.rows.clear();
    let generation = page.generation;
    s.backend.blocking(
        "app__instance_activity_dates_get",
        move |host| {
            let stamps = host
                .local_data()
                .instance_activity_dates_get(target.clone())
                .map_err(|error| error.to_string())?;
            let mut days: Vec<NaiveDate> =
                stamps.iter().filter_map(|stamp| util::day_of(util::ms(stamp))).collect();
            if days.is_empty() {
                days = model::days(&visits(host, target, Range::default())?);
            }
            days.sort_by(|a, b| b.cmp(a));
            days.dedup();
            Ok::<_, String>(days)
        },
        move |s, result, _tx| {
            let page = &mut s.features.worlds.visited;
            if page.generation != generation {
                return;
            }
            match result {
                Ok(days) => {
                    page.day.days = days;
                    page.day.days_load = Load::Ready;
                    let kept = page.day.selected.filter(|day| page.day.days.contains(day));
                    page.day.selected = kept.or_else(|| page.day.days.first().copied());
                    load_day(s);
                }
                Err(error) => page.day.days_load = Load::Failed(error),
            }
        },
    );
}

struct Loaded {
    visits: Vec<Visit>,
    rows: Vec<Activity>,
    worlds: HashMap<String, String>,
}

fn read_day(host: &Host, target: String, day: NaiveDate) -> Result<Loaded, String> {
    let range = Range {
        from: Some(util::day_start(day)),
        to: day.succ_opt().map(|next| util::day_start(next) - 1),
    };
    let visits = visits(host, target, range)?;
    let (start, end) = range.iso();
    let rows: Vec<Activity> = host
        .local_data()
        .instance_activity_rows_get(start, end)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|row| Activity {
            user_id: row.user_id,
            location: row.location,
            left_ms: util::ms(&row.created_at),
            time: row.time.max(0),
        })
        .collect();
    let mut ids: Vec<String> = rows
        .iter()
        .map(|row| parse_location(&row.location).world_id)
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    let worlds = host
        .local_data()
        .world_summaries_get(ids)
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|(_, world)| !world.name.trim().is_empty())
        .map(|(id, world)| (id, world.name.to_string()))
        .collect();
    Ok(Loaded { visits, rows, worlds })
}

pub fn load_day(s: &mut State) {
    let me = s.store.me().to_owned();
    let page = &mut s.features.worlds.visited;
    let target = page.target(&me);
    page.details = None;
    let Some(day) = page.day.selected else {
        page.rows.clear();
        page.day.rows.clear();
        page.day.load = Load::Ready;
        return;
    };
    page.day.month = super::super::dates::month_of(day);
    page.day.load = Load::Loading;
    page.day.generation += 1;
    let (generation, scope) = (page.day.generation, page.generation);
    s.backend.blocking(
        "app__instance_activity_rows_get",
        move |host| read_day(host, target, day),
        move |s, result, _tx| {
            let page = &mut s.features.worlds.visited;
            if page.day.generation != generation || page.generation != scope {
                return;
            }
            match result {
                Ok(loaded) => {
                    page.rows = loaded.visits;
                    page.day.rows = loaded.rows;
                    page.day.worlds = loaded.worlds;
                    page.day.load = Load::Ready;
                    let ids = own_worlds(s);
                    resolve_worlds(s, ids);
                    super::link::follow(s);
                }
                Err(error) => page.day.load = Load::Failed(error),
            }
        },
    );
}

/// The worlds of history rows that were logged without a name.
fn unnamed(rows: &[Visit]) -> Vec<String> {
    rows.iter()
        .filter(|row| row.world_name.is_empty())
        .map(|row| parse_location(&row.location).world_id)
        .collect()
}

/// The worlds of the target's own stays that the cache could not name.
fn own_worlds(s: &State) -> Vec<String> {
    let page = &s.features.worlds.visited;
    let target = page.target(s.store.me());
    page.day
        .rows
        .iter()
        .filter(|row| row.user_id == target)
        .map(|row| parse_location(&row.location).world_id)
        .collect()
}

/// Asks VRChat what these worlds are called. One that cannot be had is shown
/// as unknown.
fn resolve_worlds(s: &mut State, mut wanted: Vec<String>) {
    let known = &s.features.worlds.visited.day.worlds;
    wanted.retain(|id| !id.is_empty() && !known.contains_key(id));
    wanted.sort();
    wanted.dedup();
    wanted.truncate(50);
    for id in wanted {
        let asked = id.clone();
        s.backend.call(
            "app__vrchat_world_get",
            move |host| async move {
                let input = serde_json::from_value(json!({ "worldId": asked }))
                    .map_err(|error| error.to_string())?;
                crate::features::invites::vrchat_json(host.local_data().world_get(input).await)
            },
            move |s, result, _tx| {
                let name = result.ok().and_then(|json: Value| {
                    json.get("name").and_then(Value::as_str).map(str::to_owned)
                });
                if let Some(name) = name {
                    s.features.worlds.visited.day.worlds.insert(id, name);
                }
            },
        );
    }
}

fn load_settings(s: &mut State) {
    s.backend.blocking(
        "visited_settings",
        |host| {
            let bar = host
                .storage_get(day::BAR_KEY)
                .and_then(|value| value.trim().parse::<f32>().ok())
                .map_or(25.0, |value| value.clamp(1.0, 50.0));
            Ok::<_, String>(Settings {
                bar_width: bar,
                solo: host.config_bool(day::SOLO_KEY, true),
                no_friend: host.config_bool(day::NO_FRIEND_KEY, true),
                collapsed: host.config_bool(day::COLLAPSED_KEY, false),
            })
        },
        |s, result, _tx| match result {
            Ok(settings) => s.features.worlds.visited.day.settings = settings,
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Flips one of the config-backed switches.
pub fn set_switch(s: &mut State, key: &'static str, value: bool) {
    let settings = &mut s.features.worlds.visited.day.settings;
    match key {
        day::SOLO_KEY => settings.solo = value,
        day::NO_FRIEND_KEY => settings.no_friend = value,
        _ => settings.collapsed = value,
    }
    crate::features::invites::config::save(s, key, value.to_string());
}

pub fn set_bar_width(s: &mut State, width: f32, done: bool) {
    let width = width.round().clamp(1.0, 50.0);
    s.features.worlds.visited.day.settings.bar_width = width;
    if done {
        s.backend.blocking(
            "visited_set_bar_width",
            move |host| {
                host.storage_set(day::BAR_KEY.to_owned(), width.to_string());
                Ok::<_, String>(())
            },
            |s, result, _tx| {
                if let Err(error) = result {
                    s.ui.toasts.error(error);
                }
            },
        );
    }
}

pub fn delete(s: &mut State, visit: Visit) {
    if visit.events.is_empty() {
        s.ui.toasts.error(i18n::display(
            "dialog.previous_instances.error.this_user_instance_row_cannot_be_deleted_without_event_ids",
        ));
        return;
    }
    let (location, events) = (visit.location.clone(), visit.events.clone());
    s.backend.blocking(
        "app__game_log_instance_delete",
        move |host| host.local_data().game_log_instance_delete(location, events),
        move |s, result, _tx| match result {
            Ok(_) => {
                let page = &mut s.features.worlds.visited;
                page.rows.retain(|row| *row != visit);
                if page.details.as_ref().is_some_and(|d| d.visit.same(&visit)) {
                    page.details = None;
                }
                s.ui.toasts.success(i18n::display(
                    "dialog.previous_instances.success.instance_record_deleted",
                ));
                if s.features.worlds.visited.day_mode {
                    load(s);
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
