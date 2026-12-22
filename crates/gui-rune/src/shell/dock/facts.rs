//! Turning the store's friends, the dwell registry and the signed-in user into
//! the facts the list sorts and draws.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Map, Value};

use super::model::{Facts, FavoriteSet, Kind};
use crate::shell::slice::Shell;
use crate::state::State;
use crate::store::{Friend, Place, Presence};

fn text<'a>(map: &'a Map<String, Value>, key: &str) -> &'a str {
    map.get(key).and_then(Value::as_str).unwrap_or_default()
}

#[must_use]
pub fn of(friend: &Friend, sh: &Shell) -> Facts {
    let kind = match friend.presence {
        Presence::InGame(_) => Kind::Online,
        Presence::Website => Kind::Website,
        Presence::Offline => Kind::Offline,
    };
    let mut location = match &friend.presence {
        Presence::InGame(Place::Instance(tag)) => tag.clone(),
        Presence::InGame(Place::Private) => "private".to_owned(),
        Presence::InGame(Place::Traveling) => "traveling".to_owned(),
        _ => String::new(),
    };
    let dwell = sh.dwell.get(&friend.id);
    let mut kind = kind;
    // The local game log knows better than the API where someone is.
    if let Some((seen, _, true)) = dwell {
        if crate::location::is_real_instance(seen) {
            location.clone_from(seen);
            kind = Kind::Online;
        }
    }
    let since_ms = dwell.and_then(|(at, since, _)| {
        (*at == location || location == "traveling").then_some(*since).flatten()
    });
    Facts {
        id: friend.id.clone(),
        lower: friend.name.to_lowercase(),
        username: text(&friend.extra, "username").to_lowercase(),
        status: friend.status.clone(),
        kind,
        location,
        destination: text(&friend.extra, "travelingToLocation").to_owned(),
        since_ms,
        last_login: text(&friend.extra, "last_login").to_owned(),
        last_activity: text(&friend.extra, "last_activity").to_owned(),
        last_seen: sh.last_seen.get(&friend.id).cloned().unwrap_or_default(),
    }
}

/// The location the game says the user is in.
#[must_use]
pub fn game_location(s: &State, sh: &Shell) -> String {
    if !s.store.connection.game_running {
        return String::new();
    }
    sh.live
        .players
        .pointer("/context/location")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Who the game saw in the user's instance.
#[must_use]
pub fn in_my_room(sh: &Shell) -> HashSet<String> {
    sh.live
        .players
        .get("players")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|player| player.get("userId").and_then(Value::as_str))
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The signed-in user drawn like a friend.
#[must_use]
pub fn myself(s: &State, sh: &Shell) -> Option<Friend> {
    let session = s.store.session.as_ref()?;
    // A refresh after a status change is newer than the session's snapshot.
    let user = if sh.self_extra.is_object() { &sh.self_extra } else { &session.user };
    let mut friend = Friend::from_values(&session.user_id, user, None);
    if friend.name == session.user_id {
        friend.name.clone_from(&session.display_name);
    }
    let mine = game_location(s, sh);
    let api = user.get("location").and_then(Value::as_str).unwrap_or_default();
    let tag = if mine.is_empty() { api } else { &mine };
    friend.presence = if crate::location::is_real_instance(tag) {
        Presence::InGame(Place::Instance(tag.to_owned()))
    } else {
        match tag {
            "private" => Presence::InGame(Place::Private),
            "traveling" => Presence::InGame(Place::Traveling),
            _ if s.store.connection.game_running => Presence::InGame(Place::Unknown),
            _ => Presence::Website,
        }
    };
    Some(friend)
}

/// VRChat's favourite groups, then the local ones.
#[must_use]
pub fn favorite_sets(s: &State) -> Vec<FavoriteSet> {
    let favorites = &s.store.favorites;
    let by_group: &BTreeMap<String, Vec<String>> = &favorites.friends_by_group;
    let mut sets: Vec<FavoriteSet> = favorites
        .friend_groups
        .iter()
        .filter(|group| !group.key.is_empty())
        .map(|group| FavoriteSet {
            key: group.key.clone(),
            label: [&group.display_name, &group.name, &group.key]
                .into_iter()
                .find(|label| !label.is_empty())
                .cloned()
                .unwrap_or_default(),
            ids: by_group.get(&group.key).cloned().unwrap_or_default(),
        })
        .collect();
    sets.sort_by_key(|set| set.label.to_lowercase());
    sets.extend(favorites.local_friends.iter().map(|(name, ids)| FavoriteSet {
        key: format!("local:{name}"),
        label: name.clone(),
        ids: ids.clone(),
    }));
    // Before the groups arrive every favourite still counts.
    if sets.is_empty() && !favorites.friend_ids.is_empty() {
        sets.push(FavoriteSet {
            key: "all".to_owned(),
            label: crate::i18n::display("side_panel.favorite"),
            ids: favorites.friend_ids.clone(),
        });
    }
    sets
}
