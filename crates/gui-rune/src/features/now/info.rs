//! Names, pictures and head counts of the worlds on screen, and which instances
//! I visited lately. Everything is looked up through the host's cache.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput};
use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use crate::location::{is_real_instance, parse_location};
use crate::state::State;

static NEXT_INFO_REV: AtomicU64 = AtomicU64::new(1);

fn next_info_rev() -> u64 {
    NEXT_INFO_REV.fetch_add(1, Ordering::Relaxed)
}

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

#[derive(Debug, Clone)]
pub struct Info {
    pub worlds: HashMap<String, Lookup>,
    world_seen: HashMap<String, u64>,
    world_seq: u64,
    pub instances: HashMap<String, Instance>,
    /// `None` while the group is asked for, or when it could not be read.
    pub groups: HashMap<String, Option<super::groups::Group>>,
    /// Location to when I last joined it, in the past week.
    pub visited: HashMap<String, i64>,
    /// User id to when the log last saw them.
    pub last_seen: HashMap<String, String>,
    /// Globally unique revision bumped whenever cached metadata updates.
    pub revision: u64,
}

impl Default for Info {
    fn default() -> Self {
        Self {
            worlds: HashMap::new(),
            world_seen: HashMap::new(),
            world_seq: 0,
            instances: HashMap::new(),
            groups: HashMap::new(),
            visited: HashMap::new(),
            last_seen: HashMap::new(),
            revision: next_info_rev(),
        }
    }
}

impl Info {
    pub fn touch(&mut self) {
        self.revision = next_info_rev();
    }

    pub fn world(&self, world_id: &str) -> Option<&World> {
        match self.worlds.get(world_id) {
            Some(Lookup::Ready(world)) => Some(world),
            _ => None,
        }
    }

    fn record_world(&mut self, id: String, lookup: Lookup) {
        const MAX_WORLDS: usize = 512;
        if self.worlds.len() >= MAX_WORLDS && !self.worlds.contains_key(&id) {
            let mut candidates: Vec<(u64, String)> = self
                .worlds
                .iter()
                .filter(|(_, v)| !matches!(v, Lookup::Pending))
                .map(|(k, _)| (self.world_seen.get(k).copied().unwrap_or(0), k.clone()))
                .collect();
            let evict_count = (candidates.len() / 4).max(1);
            if evict_count < candidates.len() {
                candidates.select_nth_unstable_by_key(evict_count, |(seq, _)| *seq);
            }
            for (_, victim) in candidates.into_iter().take(evict_count) {
                self.worlds.remove(&victim);
                self.world_seen.remove(&victim);
            }
        }
        self.world_seq = self.world_seq.wrapping_add(1);
        let seq = self.world_seq;
        self.world_seen.insert(id.clone(), seq);
        self.worlds.insert(id, lookup);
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
        if id.is_empty() {
            continue;
        }
        if s.features.now.info.worlds.contains_key(&id) {
            s.features.now.info.world_seq = s.features.now.info.world_seq.wrapping_add(1);
            let seq = s.features.now.info.world_seq;
            s.features.now.info.world_seen.insert(id, seq);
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
        s.features.now.info.record_world(id.clone(), Lookup::Pending);
        s.features.now.info.touch();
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
            s.features.now.info.record_world(id, lookup);
            s.features.now.info.touch();
        },
    );
}

/// Asks for head counts that are missing or old.
pub fn want_instances<'a>(s: &mut State, locations: impl IntoIterator<Item = &'a str>) {
    let now = now_ms();
    const MAX_INSTANCES: usize = 256;
    if s.features.now.info.instances.len() >= MAX_INSTANCES {
        s.features.now.info.instances.retain(|_, it| now - it.asked_ms < INSTANCE_TTL_MS * 4);
    }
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
                    s.features.now.info.touch();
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
                s.features.now.info.touch();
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
                s.features.now.info.touch();
            }
            Ok(_) => {}
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
