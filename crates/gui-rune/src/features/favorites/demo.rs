//! Made-up favorites, so an offline snapshot shows the pages in use.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::model::{Local, LocalGroup, Meta};
use super::Slice;
use crate::favorites::Kind;
use crate::state::State;
use crate::store::{Favorites, Load, Place, Presence};

const PUG: &str = "wrld_00000000-0000-4000-8000-000000000001";
const ROOFTOP: &str = "wrld_00000000-0000-4000-8000-000000000002";
const LIBRARY: &str = "wrld_00000000-0000-4000-8000-000000000003";
const GONE: &str = "wrld_00000000-0000-4000-8000-000000000009";
const GROUP: &str = "grp_00000000-0000-4000-8000-000000000001";

fn person(index: usize) -> String {
    format!("usr_00000000-0000-4000-8000-{index:012}")
}

fn avatar(index: usize) -> String {
    format!("avtr_00000000-0000-4000-8000-{index:012}")
}

fn group(key: &str, name: &str, count: usize, capacity: u64, visibility: &str) -> Value {
    let tail = key.rsplit(':').next().unwrap_or_default();
    json!({ "key": key, "name": tail, "displayName": name, "count": count,
            "capacity": capacity, "visibility": visibility })
}

fn snapshot() -> Value {
    let close: Vec<String> = [0, 3, 5, 9].map(person).to_vec();
    let music: Vec<String> = [1, 7, 8, 10].map(person).to_vec();
    let worlds = [(PUG, "worlds1"), (ROOFTOP, "worlds1"), (GONE, "worlds1"), (LIBRARY, "worlds2")];
    let avatars = [1, 2, 3].map(avatar);
    let mut remote = serde_json::Map::new();
    let kept = worlds
        .iter()
        .map(|(id, tag)| ((*id).to_owned(), "world", (*tag).to_owned()))
        .chain(avatars.iter().map(|id| (id.clone(), "avatar", "avatars1".to_owned())))
        .chain(close.iter().map(|id| (id.clone(), "friend", "group_0".to_owned())))
        .chain(music.iter().map(|id| (id.clone(), "friend", "group_1".to_owned())));
    for (id, kind, tag) in kept {
        remote.insert(
            format!("fvrt_{id}"),
            json!({ "id": format!("fvrt_{id}"), "favoriteId": id, "type": kind,
                    "tags": [tag], "$groupKey": format!("{kind}:{tag}") }),
        );
    }
    let friends: Vec<&String> = close.iter().chain(&music).collect();
    json!({
        "favoriteFriendIds": friends,
        "favoriteFriendGroups": [
            group("friend:group_0", "Close friends", close.len(), 150, "private"),
            group("friend:group_1", "Music nights", music.len(), 150, "friends"),
        ],
        "groupedFavoriteFriendIdsByGroupKey": { "friend:group_0": close, "friend:group_1": music },
        "favoriteWorldIds": [PUG, ROOFTOP, GONE, LIBRARY],
        "favoriteWorldGroups": [
            group("world:worlds1", "Hangouts", 3, 100, "public"),
            group("world:worlds2", "Quiet places", 1, 1, "private"),
        ],
        "favoriteAvatarIds": avatars,
        "favoriteAvatarGroups": [group("avatar:avatars1", "Everyday", 3, 50, "private")],
        "favoritesSortOrder": [PUG, ROOFTOP, LIBRARY, GONE],
        "remoteFavoritesById": remote,
    })
}

fn local(groups: &[(i64, &str, &[&str])]) -> Local {
    let mut members = BTreeMap::new();
    for (id, _, kept) in groups {
        members.insert(id.to_string(), kept.iter().map(|id| (*id).to_owned()).collect());
    }
    Local {
        load: Load::Ready,
        groups: groups
            .iter()
            .map(|(id, name, _)| LocalGroup { id: *id, name: (*name).to_owned() })
            .collect(),
        members,
        ..Local::default()
    }
}

fn entity(slice: &mut Slice, id: &str, name: &str, author: &str, players: u32, tag: &str) {
    let detail = json!({
        "id": id, "name": name, "authorName": author, "occupants": players,
        "tags": [format!("author_tag_{tag}")], "releaseStatus": "public",
    });
    slice.details.by_id.insert(id.to_owned(), detail);
    slice.details.requested.insert(id.to_owned());
    slice.details.done.insert(id.to_owned());
}

/// Puts the two friends on the rooftop into a group's instance.
fn group_instance(s: &mut State) {
    let tag = format!("{ROOFTOP}:67890~group({GROUP})~groupAccessType(plus)~region(eu)");
    let mut before = None;
    for index in [3, 4] {
        let Some(friend) = s.store.roster.friends.get_mut(&person(index)) else { continue };
        before = friend.instance().map(str::to_owned);
        friend.presence = Presence::InGame(Place::Instance(tag.clone()));
    }
    s.store.roster.touch();
    let count = before.and_then(|old| s.features.now.info.instances.remove(&old));
    if let Some(count) = count {
        s.features.now.info.instances.insert(tag, count);
    }
}

/// Fills the three favorites pages.
pub fn demo(s: &mut State) {
    group_instance(s);
    let snapshot = snapshot();
    s.store.favorites = Favorites::from_snapshot(&snapshot, 1);
    let owner = s.store.me().to_owned();
    let slice = &mut s.features.favorites;
    slice.owner = owner;
    slice.meta = Meta::read(&snapshot, Some(1));
    slice.prefs.loaded = true;
    slice.prefs.coachmark_seen = true;
    let friends: [String; 4] = [0, 2, 4, 6].map(person);
    let friends: Vec<&str> = friends.iter().map(String::as_str).collect();
    slice.local[Kind::Friend as usize] = local(&[(1, "Game night", &friends)]);
    slice.local[Kind::World as usize] =
        local(&[(2, "To visit", &[LIBRARY, PUG]), (3, "Photo spots", &[ROOFTOP])]);
    let kept = [avatar(4), avatar(1)];
    let kept: Vec<&str> = kept.iter().map(String::as_str).collect();
    slice.local[Kind::Avatar as usize] = local(&[(4, "Costumes", &kept)]);
    entity(slice, PUG, "The Great Pug", "owlboy", 312, "social");
    entity(slice, ROOFTOP, "Midnight Rooftop", "Rin", 48, "chill");
    entity(slice, LIBRARY, "Quiet Library", "Harper", 6, "reading");
    slice.details.done.insert(GONE.to_owned());
    slice.details.requested.insert(GONE.to_owned());
    slice.details.availability.insert(GONE.to_owned(), "deleted".to_owned());
    for (index, name) in [(1, "Fox hoodie"), (2, "Winter coat"), (4, "Robot with a long name")] {
        entity(slice, &avatar(index), name, "Momo", 0, "avatar");
    }
    slice.details.done.insert(avatar(3));
    slice.details.requested.insert(avatar(3));
    for (id, name) in
        [(PUG, "The Great Pug"), (ROOFTOP, "Midnight Rooftop"), (LIBRARY, "Quiet Library")]
    {
        slice.details.world_names.insert(id.to_owned(), name.to_owned());
    }
    slice.details.group_names.insert(GROUP.to_owned(), "Night Owls".to_owned());
    slice.history.load = Load::Ready;
    slice.history.rows = vec![json!({ "id": avatar(2), "name": "Winter coat", "authorName": "Momo" })];
}
