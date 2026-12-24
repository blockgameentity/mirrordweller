//! World names, how full instances are, and when each friend was last seen.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::features::now::info;
use crate::location::parse_location;
use crate::shell::slice::{self, Population};
use crate::state::State;

/// Lookups started per tick, so a roster of hundreds does not burst the API.
const PER_TICK: usize = 4;
/// How long a head count is believed.
const POPULATION_TTL: Duration = Duration::from_secs(180);

fn parsed_body(response: &str) -> Option<Value> {
    serde_json::from_str(response).ok()
}

/// Asks for what the rows on screen are still missing.
pub fn request(s: &mut State) {
    let locations = wanted(s);
    let unnamed: Vec<String> = slice::read(s, |sh| {
        let nameless = sh.group_instances.iter().filter(|it| it.world_name.is_empty());
        nameless.map(|it| it.location.clone()).collect()
    });
    let mut all = worlds(s, &locations) && worlds(s, &unnamed);
    all &= population(s, &locations);
    if !all {
        slice::read(s, |sh| sh.more.store(true, std::sync::atomic::Ordering::Relaxed));
    }
}

/// Every instance the shell draws and knows too little of: friends' and the user's.
/// The rows of the Groups tab came with their world and head count.
fn wanted(s: &State) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut add = |tag: &str| {
        if crate::location::is_real_instance(tag) && seen.insert(tag.to_owned()) {
            out.push(tag.to_owned());
        }
    };
    slice::read(s, |sh| {
        add(&super::facts::game_location(s, sh));
        for friend in s.store.roster.friends.values() {
            if let Some(tag) = friend.instance() {
                add(tag);
            }
            if let Some(tag) = friend.extra.get("travelingToLocation").and_then(Value::as_str) {
                add(tag);
            }
        }
        for tag in sh.rooms.iter().flat_map(|(id, world)| super::rooms::uncounted(id, world)) {
            add(&tag);
        }
    });
    // Busy rooms first: they head the list.
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for friend in s.store.roster.friends.values() {
        if let Some(tag) = friend.instance() {
            *counts.entry(tag).or_insert(0) += 1;
        }
    }
    out.sort_by_key(|tag| std::cmp::Reverse(counts.get(tag.as_str()).copied().unwrap_or(0)));
    out
}

/// The names come from the cache the Now page keeps, a few new worlds at a time.
/// Whether that was all of them.
fn worlds(s: &mut State, locations: &[String]) -> bool {
    let mut seen = HashSet::new();
    let mut missing: Vec<&str> = locations
        .iter()
        .filter(|tag| {
            let id = parse_location(tag).world_id;
            !id.is_empty() && !s.features.now.info.worlds.contains_key(&id) && seen.insert(id)
        })
        .map(String::as_str)
        .collect();
    let all = missing.len() <= PER_TICK;
    missing.truncate(PER_TICK);
    info::want_worlds(s, missing);
    all
}

/// Whether every head count that is due was asked for.
fn population(s: &mut State, locations: &[String]) -> bool {
    let now = Instant::now();
    let mut missing: Vec<String> = slice::read(s, |sh| {
        locations
            .iter()
            .filter(|tag| {
                sh.asked_population
                    .get(*tag)
                    .is_none_or(|at| now.duration_since(*at) > POPULATION_TTL)
            })
            .cloned()
            .collect()
    });
    let all = missing.len() <= PER_TICK / 2;
    missing.truncate(PER_TICK / 2);
    for tag in missing {
        slice::edit_ui(s, |sh| sh.asked_population.insert(tag.clone(), now));
        let parsed = parse_location(&tag);
        s.backend.call_if(
            "app__vrchat_instance_get",
            move |host| async move {
                host.vrchat_remote().instance_get(parsed.world_id, parsed.instance_id).await
            },
            move |s, result, _tx| {
                let Ok(response) = result else { return false };
                if response.status >= 400 {
                    return false;
                }
                let Some(instance) = parsed_body(&response.data) else { return false };
                s.store.closed.learn(&instance);
                let number = |key: &str| instance.get(key).and_then(Value::as_u64);
                let population = Population {
                    users: number("userCount").or_else(|| number("n_users")),
                    capacity: number("capacity").unwrap_or_default(),
                    closed: instance.get("closedAt").is_some_and(|v| !v.is_null()),
                };
                slice::edit_ui(s, |sh| {
                    let changed = sh.population.get(&tag) != Some(&population);
                    if changed {
                        sh.population.insert(tag, population);
                        sh.rev = sh.rev.wrapping_add(1);
                    }
                    changed
                })
            },
        );
    }
    all
}

/// When each friend was last seen in game, for the "Last seen" order.
pub fn load_last_seen(s: &mut State) {
    let wanted = slice::read(s, |sh| {
        sh.prefs.sorts.contains(&Some(super::prefs::Sort::LastSeen))
    });
    if !wanted {
        return;
    }
    let (ids, names): (Vec<String>, Vec<String>) =
        s.store.roster.friends.values().map(|f| (f.id.clone(), f.name.clone())).unzip();
    if ids.is_empty() {
        return;
    }
    let account = s.store.me().to_owned();
    s.backend.blocking(
        "app__game_log_query",
        move |host| {
            let query = serde_json::from_value(json!({
                "kind": "allUserStats",
                "params": { "userIds": ids, "displayNames": names },
            }))
            .map_err(|error| error.to_string())?;
            let answer = host.local_data().game_log_query(query).map_err(|e| e.to_string())?;
            serde_json::to_value(answer).map_err(|error| error.to_string())
        },
        move |s, result, _tx| match result {
            Ok(answer) if s.store.me() == account => {
                let rows = answer.get("value").and_then(Value::as_array);
                let mut latest = std::collections::HashMap::<String, String>::new();
                let by_name: std::collections::HashMap<&str, &str> = s
                    .store
                    .roster
                    .friends
                    .values()
                    .map(|f| (f.name.as_str(), f.id.as_str()))
                    .collect();
                for row in rows.into_iter().flatten() {
                    let field = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or("");
                    let id = match field("userId") {
                        "" => by_name.get(field("displayName")).copied().unwrap_or(""),
                        id => id,
                    };
                    let seen = field("lastSeen");
                    let entry = latest.entry(id.to_owned()).or_default();
                    if seen > entry.as_str() {
                        seen.clone_into(entry);
                    }
                }
                slice::edit(s, |sh| sh.last_seen = latest);
            }
            Ok(_) => {}
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
