//! The names and pictures behind favorite ids: worlds, avatars, and friends the
//! roster does not know.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use vrcx_0_application::social::VrchatGroupProfileInput;
use vrcx_0_runtime_host_desktop::local_data::{AvatarGetInput, WorldGetInput};

use super::host::answer;
use super::model::Src;
use crate::favorites::Kind;
use crate::location::parse_location;
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Details {
    /// World and avatar objects by id.
    pub by_id: BTreeMap<String, Value>,
    /// Worlds VRChat no longer shows: `deleted`, `private` or `unverified`.
    pub availability: BTreeMap<String, String>,
    /// Ids already asked for.
    pub requested: BTreeSet<String>,
    /// Ids whose request has ended, with or without an answer.
    pub done: BTreeSet<String>,
    /// People who are favorites but not friends.
    pub users: BTreeMap<String, Value>,
    /// World names for where friends are.
    pub world_names: BTreeMap<String, String>,
    pub group_names: BTreeMap<String, String>,
}

/// Whether an object says anything worth drawing.
#[must_use]
pub fn displayable(detail: &Value) -> bool {
    let text = ["name", "authorName", "thumbnailImageUrl", "imageUrl", "description", "releaseStatus"];
    text.iter().any(|key| detail[*key].as_str().is_some_and(|it| !it.is_empty()))
        || detail["tags"].as_array().is_some_and(|tags| !tags.is_empty())
}

/// The ids in every group of a kind, VRChat's and local.
#[must_use]
pub fn all_ids(s: &State, kind: Kind) -> Vec<String> {
    let favorites = &s.store.favorites;
    let remote = match kind {
        Kind::Friend => &favorites.friend_ids,
        Kind::World => &favorites.world_ids,
        Kind::Avatar => &favorites.avatar_ids,
    };
    let mut ids = s.features.favorites.local[kind as usize].all_ids();
    ids.extend(remote.iter().cloned());
    ids.sort();
    ids.dedup();
    ids
}

/// Asks for what is about to be drawn and is not known yet. `everything` covers
/// every group, as searching and exporting do.
pub fn want(s: &mut State, kind: Kind, everything: bool) {
    let ids = if everything || kind == Kind::Avatar {
        all_ids(s, kind)
    } else {
        super::groups::selected(s, kind)
            .filter(|group| group.src != Src::History)
            .map(|group| super::items::ids_of(s, kind, &group))
            .unwrap_or_default()
    };
    match kind {
        Kind::Friend => friends(s, ids),
        Kind::World | Kind::Avatar => entities(s, kind, ids),
    }
}

fn friends(s: &mut State, ids: Vec<String>) {
    let here: BTreeSet<String> = ids
        .iter()
        .filter_map(|id| s.store.roster.friends.get(id)?.instance())
        .map(|location| parse_location(location).world_id)
        .filter(|id| !id.is_empty())
        .collect();
    let in_groups: BTreeSet<String> = ids
        .iter()
        .filter_map(|id| s.store.roster.friends.get(id)?.instance())
        .filter_map(|location| parse_location(location).group_id)
        .collect();
    for group_id in in_groups {
        group_name(s, group_id);
    }
    for world_id in here {
        world_name(s, world_id);
    }
    for id in ids {
        let details = &mut s.features.favorites.details;
        if s.store.roster.friends.contains_key(&id) || !details.requested.insert(id.clone()) {
            continue;
        }
        let asked = id.clone();
        s.backend.call(
            "app__user_get",
            move |host| async move {
                answer(host.get_user_via_cache(asked, false, false, None).await)
            },
            move |s, result: Result<Value, String>, _| {
                let details = &mut s.features.favorites.details;
                details.done.insert(id.clone());
                // Without an answer the row keeps its fallback name.
                if let Ok(user) = result {
                    details.users.insert(id, user);
                }
            },
        );
    }
}

fn world_name(s: &mut State, world_id: String) {
    let details = &mut s.features.favorites.details;
    if details.world_names.contains_key(&world_id) {
        return;
    }
    details.world_names.insert(world_id.clone(), String::new());
    let asked = world_id.clone();
    s.backend.call(
        "app__world_get",
        move |host| async move {
            let input = WorldGetInput { world_id: asked, force: false, full: false };
            answer(host.local_data().world_get(input).await)
        },
        move |s, result: Result<Value, String>, _| {
            if let Ok(world) = result {
                let name = world["name"].as_str().unwrap_or_default().to_owned();
                s.features.favorites.details.world_names.insert(world_id, name);
            }
        },
    );
}

fn group_name(s: &mut State, group_id: String) {
    let details = &mut s.features.favorites.details;
    if details.group_names.contains_key(&group_id) {
        return;
    }
    details.group_names.insert(group_id.clone(), String::new());
    let input = VrchatGroupProfileInput { group_id: group_id.clone(), include_roles: false };
    s.backend.call(
        "app__vrchat_group_profile_get",
        move |host| async move { answer(host.groups().get(input).await) },
        move |s, result: Result<Value, String>, _| {
            // Without an answer the location is shown without its group.
            if let Ok(group) = result {
                let name = group["name"].as_str().unwrap_or_default().to_owned();
                s.features.favorites.details.group_names.insert(group_id, name);
            }
        },
    );
}

/// The author tags and the like that the hydrate command files entries by.
fn tags(s: &State, kind: Kind) -> (Vec<String>, Vec<String>) {
    let mut entities = Vec::new();
    let mut groups = Vec::new();
    for entry in s.store.favorites.remote.values() {
        let entry_kind = entry["type"].as_str().unwrap_or_default();
        let matches = match kind {
            Kind::Avatar => entry_kind == "avatar",
            _ => entry_kind == "world" || entry_kind == "vrcPlusWorld",
        };
        if !matches {
            continue;
        }
        let tag = entry["tags"][0].as_str().unwrap_or_default().to_owned();
        if !tag.is_empty() && !groups.contains(&tag) {
            groups.push(tag.clone());
            entities.push(tag);
        }
    }
    if let Some(group) = super::groups::selected(s, kind).filter(|group| group.src == Src::Remote) {
        groups.retain(|tag| tag != &group.api_name);
        groups.insert(0, group.api_name);
    }
    (entities, groups)
}

fn entities(s: &mut State, kind: Kind, ids: Vec<String>) {
    let requested = &mut s.features.favorites.details.requested;
    let wanted: Vec<String> = ids.into_iter().filter(|id| requested.insert(id.clone())).collect();
    if wanted.is_empty() {
        return;
    }
    let remote = match kind {
        Kind::World => s.store.favorites.world_ids.clone(),
        _ => s.store.favorites.avatar_ids.clone(),
    };
    let (avatar_tags, group_tags) = tags(s, kind);
    super::hydrate::run(s, kind, remote, wanted, avatar_tags, group_tags);
}

/// An avatar the hydrate command could not describe, from the local cache.
pub fn avatar_fallback(s: &mut State, avatar_id: String) {
    let asked = avatar_id.clone();
    s.backend.call(
        "app__avatar_get",
        move |host| async move {
            let input = AvatarGetInput { avatar_id: asked, full: false, fresh: false };
            host.local_data()
                .avatar_get(input)
                .await
                .map(|found| found.map(|it| it.into_value()))
                .map_err(|error| error.to_string())
        },
        move |s, result: Result<Option<Value>, String>, _| {
            if let Ok(Some(avatar)) = result {
                s.features.favorites.details.by_id.insert(avatar_id, avatar);
            }
        },
    );
}

