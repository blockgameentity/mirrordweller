//! Fetching the world and what this computer knows about it.

use std::collections::BTreeMap;
use std::time::Instant;

use rune::{TextEdit, Tx};
use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use super::model::{World, answer};
use crate::i18n;
use crate::state::State;
use crate::store::{Load, Shelf, SETTLED};

/// One earlier visit of mine.
#[derive(Debug, Clone, Default)]
pub struct Visit {
    pub location: String,
    pub created_at: String,
    pub group_name: String,
    pub time: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Friend {
    pub id: String,
    pub name: String,
}

/// What this computer and this account know about the world.
#[derive(Debug, Clone, Default)]
pub struct Personal {
    pub memo: TextEdit,
    pub memo_saved: String,
    pub visits: Vec<Visit>,
    pub friend_count: i64,
    pub friends_last: String,
    pub friends: Vec<Friend>,
    pub persist: bool,
    /// 1 like, -1 dislike, 0 none.
    pub rating: i64,
    /// Package sizes by platform name.
    pub sizes: BTreeMap<&'static str, String>,
    /// Bytes and folder of the cached download.
    pub cache: Option<(u64, String)>,
}

/// Shows `entity`, a world ID or a location; the same one again is left alone.
pub fn open(s: &mut State, entity: &str) {
    let wv = &mut s.features.worldview;
    if wv.entity == entity && wv.load != Load::Idle && !matches!(wv.load, Load::Failed(_)) {
        return;
    }
    let (id, location) = match entity.split_once(':') {
        Some((id, _)) => (id.to_owned(), entity.to_owned()),
        None => (entity.to_owned(), String::new()),
    };
    let tab = wv.tab;
    let times = std::mem::take(&mut wv.rooms.times);
    let hover = std::mem::take(&mut wv.hover);

    let generation = wv.generation + 1;
    let mut kept = put_away(std::mem::take(wv));
    if let Some((slice, at, fresh)) = kept.take(entity) {
        *wv = super::Slice { generation, tab, hover, kept, read: Some(at), ..slice };
        wv.rooms.times = times;
        super::shots::supported(s);
        if fresh {
            super::loaded(s, true);
        } else {
            s.features.worldview.read = Some(Instant::now());
            s.features.worldview.rooms.asked.clear();
            world(s, false);
            personal(s);
        }
        return;
    }
    *wv = super::Slice {
        entity: entity.to_owned(),
        id,
        location,
        generation,
        load: Load::Loading,
        tab,
        hover,
        kept,
        read: Some(Instant::now()),
        rooms: super::instance_data::Rooms { times, ..Default::default() },
        ..Default::default()
    };
    world(s, false);
    super::shots::supported(s);
    personal(s);
}

/// Keeps what was read of the world for coming back to it.
fn put_away(old: super::Slice) -> Shelf<super::Slice> {
    let super::Slice { entity, id, location, load, world, personal, rooms, read, mut kept, .. } = old;
    if load == Load::Ready && world.is_some() {
        let at = read.unwrap_or_else(Instant::now);
        let slice = super::Slice { entity: entity.clone(), id, location, load, world, personal, rooms, ..Default::default() };
        kept.put(&entity, at, at.elapsed() > SETTLED, slice);
    }
    kept
}

/// Reads the head of `id` before it is opened.
pub fn ahead(s: &mut State, id: &str) {
    let wv = &s.features.worldview;
    if wv.entity == id || wv.kept.has(id) {
        return;
    }
    let id = id.to_owned();
    let input = WorldGetInput { world_id: id.split(':').next().unwrap_or_default().to_owned(), force: false, full: true };
    s.backend.call(
        "world_get",
        move |host| async move { host.local_data().world_get(input).await },
        move |s, result, _| {
            let world = result.and_then(|response| answer(response.status, &response.data)).ok().and_then(World::parse);
            let Some(world) = world else { return };
            s.ui.images.fetch_ahead(&s.backend, &world.image_url);
            if s.features.worldview.entity == id {
                return;
            }
            let location = if id.contains(':') { id.clone() } else { String::new() };
            let slice = super::Slice { entity: id.clone(), id: world.id.clone(), location, load: Load::Ready, world: Some(world), ..Default::default() };
            s.features.worldview.kept.put(&id, Instant::now(), false, slice);
        },
    );
}

pub fn reload(s: &mut State, _: &mut Tx) {
    s.features.worldview.load = Load::Loading;
    world(s, true);
    personal(s);
}

/// Asks VRChat again and says so.
pub fn refresh(s: &mut State) {
    world(s, true);
    personal(s);
}

fn world(s: &mut State, force: bool) {
    let wv = &s.features.worldview;
    let (id, generation) = (wv.id.clone(), wv.generation);
    let input = WorldGetInput { world_id: id.clone(), force, full: true };
    s.backend.call(
        "world_get",
        move |host| async move { host.local_data().world_get(input).await },
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let parsed = result.and_then(|response| {
                answer(response.status, &response.data).and_then(|json| {
                    World::parse(json)
                        .ok_or_else(|| i18n::display_with("dialog.world.error.world_not_found_description", &[("worldId", &id)]))
                })
            });
            match parsed {
                Ok(world) => {
                    s.features.worldview.load = Load::Ready;
                    if let Some(active) = s.dialog.active.as_mut() {
                        if active.entity_id == s.features.worldview.entity && !world.name.is_empty() {
                            active.title = world.name.clone();
                        }
                    }
                    crate::store::history::details(s, crate::entitydialog::Kind::World, &world.id, &world.name, &world.raw);
                    s.features.worldview.world = Some(world);
                    super::loaded(s, force);
                }
                // Keep showing what is there when a refresh fails.
                Err(error) if s.features.worldview.world.is_some() => {
                    s.features.worldview.load = Load::Ready;
                    s.ui.toasts.error(error);
                }
                Err(error) => s.features.worldview.load = Load::Failed(error),
            }
        },
    );
}

/// What this computer remembers about the world.
fn personal(s: &mut State) {
    let wv = &s.features.worldview;
    let (id, generation) = (wv.id.clone(), wv.generation);
    let world_id = id.clone();
    s.backend.blocking(
        "memo_get_world",
        move |host| host.local_data().memo_get_world(world_id),
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let memo = result.ok().flatten().map(|memo| memo.memo).unwrap_or_default();
            let personal = &mut s.features.worldview.personal;
            personal.memo = TextEdit::new(memo.clone());
            personal.memo_saved = memo;
        },
    );
    visits(s);
    let world_id = id.clone();
    s.backend.blocking(
        "world_friend_visits",
        move |host| host.local_data().world_friend_visits(world_id),
        move |s, result, _| {
            let Ok(found) = result else {
                return;
            };
            if !s.features.worldview.is(generation) {
                return;
            }
            let personal = &mut s.features.worldview.personal;
            personal.friend_count = found.friend_count;
            personal.friends_last = found.last_visited_at.clone();
            personal.friends = found
                .friends
                .into_iter()
                .map(|friend| Friend { id: friend.user_id, name: friend.display_name })
                .collect();
        },
    );
    let me = s.store.me().to_owned();
    let world_id = id.clone();
    s.backend.call(
        "world_persistent_data_exists",
        move |host| async move { host.worlds().persistent_data_exists(me, world_id).await },
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let found = result.ok().and_then(|response| answer(response.status, &response.data).ok());
            s.features.worldview.personal.persist = found.is_some_and(|value| value != serde_json::Value::Bool(false));
        },
    );
    let world_id = id;
    s.backend.call(
        "world_rating_get",
        move |host| async move { host.worlds().rating_get(world_id).await },
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let found = result.ok().and_then(|response| answer(response.status, &response.data).ok());
            s.features.worldview.personal.rating = found.map_or(0, |value| rating(&value));
        },
    );
}

pub fn rating(value: &serde_json::Value) -> i64 {
    match value.get("value").and_then(serde_json::Value::as_str) {
        Some("like") => 1,
        Some("dislike") => -1,
        _ => 0,
    }
}

pub fn visits(s: &mut State) {
    let wv = &s.features.worldview;
    let (id, generation) = (wv.id.clone(), wv.generation);
    s.backend.blocking(
        "previous_instances_by_world_id",
        move |host| host.local_data().previous_instances_by_world_id(id),
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let rows = match result {
                Ok(rows) => rows,
                Err(error) => return s.ui.toasts.error(error),
            };
            let mut visits: Vec<Visit> = rows
                .into_iter()
                .map(|row| Visit {
                    location: row.location,
                    created_at: row.created_at,
                    group_name: row.group_name,
                    time: row.time,
                })
                .collect();
            visits.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            s.features.worldview.personal.visits = visits;
        },
    );
}
