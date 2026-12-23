//! Names, pictures and head counts of the worlds on screen, and which instances
//! I visited lately. Everything is looked up through the host's cache.

use std::collections::HashMap;

use serde_json::Value;
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput};
use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use crate::location::{is_real_instance, parse_location};
use crate::state::State;

/// How long an instance's head count is trusted.
const INSTANCE_TTL_MS: i64 = 180_000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct World {
    pub name: String,
    pub image: String,
    pub thumbnail: String,
    pub capacity: i64,
    pub author_name: String,
    pub author_id: String,
    pub description: String,
    pub release_status: String,
    pub labs: bool,
    pub avatar_scaling_disabled: bool,
}

impl World {
    pub fn from_json(json: &Value) -> Self {
        let text = |key: &str| {
            json.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
        };
        let tagged = |tag: &str| {
            json.get("tags")
                .and_then(Value::as_array)
                .is_some_and(|tags| tags.iter().any(|it| it.as_str() == Some(tag)))
        };
        Self {
            name: text("name"),
            image: text("imageUrl"),
            thumbnail: text("thumbnailImageUrl"),
            capacity: json.get("capacity").and_then(Value::as_i64).unwrap_or_default(),
            author_name: text("authorName"),
            author_id: text("authorId"),
            description: text("description"),
            release_status: text("releaseStatus"),
            labs: tagged("system_labs"),
            avatar_scaling_disabled: tagged("feature_avatar_scaling_disabled"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Lookup {
    Pending,
    Ready(World),
    Failed,
}

#[derive(Debug, Clone, Default)]
pub struct Instance {
    pub users: Option<i64>,
    pub capacity: Option<i64>,
    pub asked_ms: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Info {
    pub worlds: HashMap<String, Lookup>,
    pub instances: HashMap<String, Instance>,
    /// `None` while the group is asked for, or when it could not be read.
    pub groups: HashMap<String, Option<super::groups::Group>>,
    /// Location to when I last joined it, in the past week.
    pub visited: HashMap<String, i64>,
    /// User id to when the log last saw them.
    pub last_seen: HashMap<String, String>,
}

impl Info {
    pub fn world(&self, world_id: &str) -> Option<&World> {
        match self.worlds.get(world_id) {
            Some(Lookup::Ready(world)) => Some(world),
            _ => None,
        }
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// The world's name for a location. A raw id is never shown.
pub fn world_name(s: &State, location: &str, record: Option<&serde_json::Map<String, Value>>) -> String {
    let parsed = parse_location(location);
    if let Some(world) = s.features.now.info.world(&parsed.world_id) {
        if !world.name.is_empty() {
            return world.name.clone();
        }
    }
    let live = &s.features.now.live;
    if live.location == location && !live.world_name.is_empty() {
        return live.world_name.clone();
    }
    let known = record.and_then(|record| {
        let direct = |key: &str| record.get(key).and_then(Value::as_str);
        direct("worldName")
            .or_else(|| record.get("world")?.get("name")?.as_str())
            .or_else(|| direct("locationName"))
            .filter(|name| !name.is_empty() && !name.starts_with("wrld_"))
    });
    if let Some(name) = known {
        return name.to_owned();
    }
    match s.features.now.info.worlds.get(&parsed.world_id) {
        Some(Lookup::Pending) => crate::i18n::t("ui.now.world_loading", "Loading world\u{2026}"),
        _ => crate::i18n::display("browse_history.unknown.world"),
    }
}

/// Asks for every world of `locations` that was never asked for.
pub fn want_worlds<'a>(s: &mut State, locations: impl IntoIterator<Item = &'a str>) {
    for location in locations {
        if !is_real_instance(location) {
            continue;
        }
        let id = parse_location(location).world_id;
        if id.is_empty() || s.features.now.info.worlds.contains_key(&id) {
            continue;
        }
        load_world(s, id);
    }
}

pub fn load_world(s: &mut State, id: String) {
    load_world_as(s, id, false);
}

/// The instance header also wants the author, description and tags.
pub fn load_world_full(s: &mut State, id: String) {
    load_world_as(s, id, true);
}

fn load_world_as(s: &mut State, id: String, full: bool) {
    if !matches!(s.features.now.info.worlds.get(&id), Some(Lookup::Ready(_))) {
        s.features.now.info.worlds.insert(id.clone(), Lookup::Pending);
    }
    let requested = id.clone();
    s.backend.call(
        "app__world_get",
        move |host| async move {
            host.local_data()
                .world_get(WorldGetInput { world_id: requested, force: false, full })
                .await
                .map_err(|error| error.to_string())
                .and_then(|response| {
                    if !(200..300).contains(&response.status) {
                        return Err(format!("world lookup answered {}", response.status));
                    }
                    serde_json::from_str::<Value>(&response.data).map_err(|error| error.to_string())
                })
        },
        move |s, result, _| {
            let lookup = match result {
                Ok(json) => Lookup::Ready(World::from_json(&json)),
                Err(_) if s.features.now.info.world(&id).is_some() => return,
                Err(_) => Lookup::Failed,
            };
            s.features.now.info.worlds.insert(id, lookup);
        },
    );
}

/// Asks for head counts that are missing or old.
pub fn want_instances<'a>(s: &mut State, locations: impl IntoIterator<Item = &'a str>) {
    let now = now_ms();
    for location in locations {
        let parsed = parse_location(location);
        if !parsed.is_real_instance || parsed.world_id.is_empty() {
            continue;
        }
        let known = s.features.now.info.instances.get(location);
        if known.is_some_and(|it| now - it.asked_ms < INSTANCE_TTL_MS) {
            continue;
        }
        let entry = s.features.now.info.instances.entry(location.to_owned()).or_default();
        entry.asked_ms = now;
        let key = location.to_owned();
        s.backend.call(
            "app__vrchat_instance_get",
            move |host| async move {
                host.vrchat_remote()
                    .instance_get(parsed.world_id, parsed.instance_id)
                    .await
                    .map_err(|error| error.to_string())
                    .and_then(|response| {
                        if !(200..300).contains(&response.status) {
                            return Err(format!("instance lookup answered {}", response.status));
                        }
                        serde_json::from_str::<Value>(&response.data)
                            .map_err(|error| error.to_string())
                    })
            },
            move |s, result, _| {
                // A closed or private instance has no count; the row then shows none.
                let Ok(json) = result else { return };
                s.store.closed.learn(&json);
                let number = |key: &str| json.get(key).and_then(Value::as_i64);
                if let Some(entry) = s.features.now.info.instances.get_mut(&key) {
                    entry.users = number("userCount").or_else(|| number("n_users"));
                    entry.capacity = number("capacity");
                }
            },
        );
    }
}

pub fn load_visited(s: &mut State) {
    let me = s.store.me().to_owned();
    let since = (chrono::Utc::now() - chrono::Duration::days(7))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    s.backend.blocking(
        "app__game_log_query",
        move |host| {
            host.local_data().game_log_query(GameLogQuery::InstanceJoinHistory {
                user_id: me,
                created_at: since,
            })
        },
        |s, result, _| match result {
            Ok(GameLogQueryOutput::InstanceJoinHistory(rows)) => {
                let visited = &mut s.features.now.info.visited;
                visited.clear();
                for row in rows {
                    let Ok(at) = chrono::DateTime::parse_from_rfc3339(&row.created_at) else {
                        continue;
                    };
                    let entry = visited.entry(row.location).or_default();
                    *entry = (*entry).max(at.timestamp_millis());
                }
            }
            Ok(_) => {}
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn load_last_seen(s: &mut State) {
    let user_ids: Vec<String> = s.store.roster.friends.keys().cloned().collect();
    let display_names = s.store.roster.friends.values().map(|it| it.name.clone()).collect();
    s.backend.blocking(
        "app__game_log_query",
        move |host| {
            host.local_data()
                .game_log_query(GameLogQuery::AllUserStats { user_ids, display_names })
        },
        |s, result, _| match result {
            Ok(GameLogQueryOutput::AllUserStats(rows)) => {
                s.features.now.info.last_seen =
                    rows.into_iter().map(|row| (row.user_id, row.last_seen)).collect();
            }
            Ok(_) => {}
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
