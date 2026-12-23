//! Keeping the favorites current from the runtime's events.

use rune::Tx;
use serde_json::Value;

use super::model::{self, Meta, KINDS};
use crate::backend::events::Event;
use crate::state::State;
use crate::store::Favorites;

pub fn on_event(s: &mut State, event: &Event, tx: &mut Tx) {
    let me = s.store.me().to_owned();
    if s.features.favorites.owner != me {
        // Another account's favorites must not show for a moment.
        s.features.favorites = super::Slice { owner: me.clone(), ..super::Slice::default() };
    }
    let payload = &event.payload;
    match event.name.as_str() {
        "authenticatedRuntimePhase" if payload["userId"].as_str() == Some(&*me) => {
            let run_id = payload["runId"].as_u64();
            let snapshot = &payload["favoritesBaseline"]["snapshot"];
            if snapshot.is_object() && s.features.favorites.meta.run_id != run_id {
                s.features.favorites.meta = Meta::read(snapshot, run_id);
                super::data::reload_loaded(s);
                super::synced(s, tx);
            }
        }
        "favoritesChanged" if payload["ownerUserId"].as_str() == Some(&*me) => {
            changed(s, payload, tx);
        }
        "sharedCollectionImportStatus" => super::import::status(s, payload),
        _ => {}
    }
}

fn changed(s: &mut State, payload: &Value, tx: &mut Tx) {
    let changes = payload["changes"].as_array().map_or(&[][..], Vec::as_slice);
    for change in changes {
        match change["type"].as_str() {
            Some("remoteAdded") => {
                add(&mut s.store.favorites, &change["favorite"]);
                if let Some(id) = change["favorite"]["favoriteId"].as_str() {
                    let order = &mut s.features.favorites.meta.sort_order;
                    order.values_mut().for_each(|position| *position += 1);
                    order.insert(id.to_owned(), 0);
                }
            }
            Some("remoteRemoved") => {
                remove(&mut s.store.favorites, change["objectId"].as_str().unwrap_or_default());
            }
            _ => {}
        }
    }
    if payload["local"].as_bool() == Some(true) {
        for kind in KINDS {
            let scope = payload["kind"].as_str().unwrap_or("unknown");
            let loaded = s.features.favorites.local[kind as usize].load != crate::store::Load::Idle;
            if loaded && (scope == kind.key() || scope == "unknown") {
                super::data::load_local(s, kind);
            }
        }
    }
    let stale = changes.is_empty() || payload["requiresRefresh"].as_bool() == Some(true);
    if payload["remote"].as_bool() == Some(true) && stale {
        super::refresh::baseline(s);
    }
    super::synced(s, tx);
}

/// Drops the record `id` names, either its own id or the thing it points at.
fn remove(favorites: &mut Favorites, id: &str) {
    let found = favorites
        .remote
        .iter()
        .find(|(key, entry)| key.as_str() == id || entry["favoriteId"].as_str() == Some(id))
        .map(|(key, _)| key.clone());
    let Some(entry) = found.and_then(|key| favorites.remote.remove(&key)) else {
        return;
    };
    let target = entry["favoriteId"].as_str().unwrap_or_default();
    let group = model::entry_group(&entry);
    for ids in [
        &mut favorites.friend_ids,
        &mut favorites.world_ids,
        &mut favorites.avatar_ids,
    ] {
        ids.retain(|it| it != target);
    }
    for ids in favorites
        .friends_by_group
        .values_mut()
        .chain(favorites.worlds_by_group.values_mut())
    {
        ids.retain(|it| it != target);
    }
    count(favorites, &group, false);
    favorites.revision += 1;
}

fn add(favorites: &mut Favorites, entry: &Value) {
    let (Some(record), Some(target)) = (entry["id"].as_str(), entry["favoriteId"].as_str()) else {
        return;
    };
    remove(favorites, target);
    let group = model::entry_group(entry);
    let target = target.to_owned();
    match entry["type"].as_str().unwrap_or_default() {
        "friend" => {
            favorites.friend_ids.push(target.clone());
            favorites.friends_by_group.entry(group.clone()).or_default().push(target);
        }
        "world" | "vrcPlusWorld" => {
            favorites.world_ids.push(target.clone());
            favorites.worlds_by_group.entry(group.clone()).or_default().push(target);
        }
        "avatar" => favorites.avatar_ids.push(target),
        _ => return,
    }
    favorites.remote.insert(record.to_owned(), entry.clone());
    count(favorites, &group, true);
    favorites.revision += 1;
}

fn count(favorites: &mut Favorites, key: &str, up: bool) {
    let groups = favorites
        .friend_groups
        .iter_mut()
        .chain(favorites.world_groups.iter_mut())
        .chain(favorites.avatar_groups.iter_mut());
    for group in groups.filter(|group| group.key == key) {
        group.count = if up { group.count + 1 } else { group.count.saturating_sub(1) };
    }
}
