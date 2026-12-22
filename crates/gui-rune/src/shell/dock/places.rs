//! World names, how full instances are, and when each friend was last seen.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use crate::location::parse_location;
use crate::shell::slice::{self, Population, WorldInfo};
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
    worlds(s, &locations);
    population(s, &locations);
}

/// Every instance the shell draws: friends', the user's and the group rows'.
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
        for instance in &sh.group_instances {
            add(&super::groups_data::location_of(instance));
        }
    });
    // Busy rooms first: they head the list.
    out.sort_by_cached_key(|tag| {
        std::cmp::Reverse(
            s.store.roster.friends.values().filter(|f| f.instance() == Some(tag.as_str())).count(),
        )
    });
    out
}

fn worlds(s: &mut State, locations: &[String]) {
    let missing: Vec<String> = slice::read(s, |sh| {
        let mut ids = HashSet::new();
        locations
            .iter()
            .map(|tag| parse_location(tag).world_id)
            .filter(|id| !id.is_empty() && !sh.asked_worlds.contains(id) && ids.insert(id.clone()))
            .take(PER_TICK)
            .collect()
    });
    for id in missing {
        slice::edit(s, |sh| sh.asked_worlds.insert(id.clone()));
        let requested = id.clone();
        s.backend.call(
            "app__world_get",
            move |host| async move {
                host.local_data()
                    .world_get(WorldGetInput { world_id: requested, force: false, full: false })
                    .await
            },
            move |s, result, _tx| {
                let Ok(response) = result else { return };
                let Some(world) = parsed_body(&response.data) else { return };
                let text = |key: &str| {
                    world.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
                };
                let info = WorldInfo {
                    name: text("name"),
                    capacity: world.get("capacity").and_then(Value::as_u64).unwrap_or_default(),
                };
                slice::edit(s, |sh| sh.worlds.insert(id, info));
            },
        );
    }
}

fn population(s: &mut State, locations: &[String]) {
    let now = Instant::now();
    let missing: Vec<String> = slice::read(s, |sh| {
        locations
            .iter()
            .filter(|tag| {
                sh.asked_population
                    .get(*tag)
                    .is_none_or(|at| now.duration_since(*at) > POPULATION_TTL)
            })
            .take(PER_TICK / 2)
            .cloned()
            .collect()
    });
    for tag in missing {
        slice::edit(s, |sh| sh.asked_population.insert(tag.clone(), now));
        let parsed = parse_location(&tag);
        s.backend.call(
            "app__vrchat_instance_get",
            move |host| async move {
                host.vrchat_remote().instance_get(parsed.world_id, parsed.instance_id).await
            },
            move |s, result, _tx| {
                let Ok(response) = result else { return };
                if response.status >= 400 {
                    return;
                }
                let Some(instance) = parsed_body(&response.data) else { return };
                let number = |key: &str| instance.get(key).and_then(Value::as_u64);
                let population = Population {
                    users: number("userCount").or_else(|| number("n_users")),
                    capacity: number("capacity").unwrap_or_default(),
                    closed: instance.get("closedAt").is_some_and(|v| !v.is_null()),
                };
                slice::edit(s, |sh| sh.population.insert(tag, population));
            },
        );
    }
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
