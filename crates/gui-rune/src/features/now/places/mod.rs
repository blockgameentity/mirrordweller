//! "Friends by place": the route's state and what it reads from the app.

pub mod menu;
mod card;
mod group_rooms;
mod people;
pub mod model;
pub mod rows;
mod sort;
pub mod toolbar;
pub mod view;
mod worlds;

use std::collections::HashSet;

use rune::{PointerPress, TextEdit};

use super::info::{self, world_name};
use super::live::my_location;
use crate::location::{is_real_instance, parse_location};
use crate::state::State as App;
use crate::store::{Friend, Place, Presence};
use model::{Bucket, Favorites, Options, Person, Segment, Spot};

#[derive(Debug, Clone, Default)]
pub struct State {
    pub segment: Segment,
    pub search: TextEdit,
    pub collapsed: HashSet<String>,
    /// The right-click menu and where it was asked for.
    pub menu: Option<(Target, PointerPress)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Friend(String),
    Instance(String),
}

fn mine(s: &App) -> String {
    let location = my_location(s);
    if s.features.now.live.game_running && is_real_instance(&location) {
        location
    } else {
        String::new()
    }
}

/// My instance, for the line at the top. Known from VRChat even with the game
/// closed.
pub fn here(s: &App) -> String {
    let location = my_location(s);
    if is_real_instance(&location) {
        location
    } else {
        String::new()
    }
}

fn person(s: &App, friend: &Friend, with_me: bool) -> Person {
    let now = &s.features.now;
    let extra = now.live.presence.get(&friend.id);
    let text = |key: &str| {
        friend.extra.get(key).and_then(serde_json::Value::as_str).unwrap_or_default().to_owned()
    };
    let pending_offline = extra.is_some_and(|extra| extra.pending_offline);
    let bucket = match friend.presence {
        Presence::InGame(_) => Bucket::Online,
        Presence::Website => Bucket::Active,
        Presence::Offline if pending_offline => Bucket::Online,
        Presence::Offline => Bucket::Offline,
    };
    let heading = extra.map(|extra| extra.traveling_to.as_str()).filter(|to| is_real_instance(to));
    let traveling = !with_me
        && (heading.is_some() || friend.presence == Presence::InGame(Place::Traveling));
    let spot = if with_me {
        Spot::At(mine(s))
    } else if let Some(to) = heading {
        Spot::At(to.to_owned())
    } else {
        match &friend.presence {
            Presence::InGame(Place::Instance(tag)) => Spot::At(tag.clone()),
            Presence::InGame(Place::Private) => Spot::Private,
            Presence::InGame(Place::Traveling) => Spot::Traveling,
            _ => extra
                .filter(|extra| pending_offline && is_real_instance(&extra.place))
                .map_or(Spot::Nowhere, |extra| Spot::At(extra.place.clone())),
        }
    };
    let at_spot = |location: &str| matches!(&spot, Spot::At(at) if at == location);
    let since_ms = now
        .live
        .times
        .get(&friend.id)
        .filter(|(location, _)| at_spot(location))
        .and_then(|(_, since)| *since)
        .or_else(|| {
            let known = now.arrivals.known.get(&friend.id);
            known.filter(|(location, _)| at_spot(location)).map(|(_, since)| *since)
        });
    let place_words = match &spot {
        Spot::At(location) => {
            let parsed = parse_location(location);
            [
                world_name(s, location, Some(&friend.extra)),
                text("groupName"),
                parsed.access_type_name,
                parsed.instance_name,
            ]
            .join(" \u{b7} ")
            .to_lowercase()
        }
        _ => String::new(),
    };
    Person {
        id: friend.id.clone(),
        lower_name: friend.name.to_lowercase(),
        name: friend.name.clone(),
        username: text("username"),
        status: friend.status.clone(),
        status_text: friend.status_text.clone(),
        bucket,
        spot,
        traveling,
        pending_offline,
        with_me,
        online_since: extra.and_then(|extra| extra.online_since),
        last_login: text("last_login"),
        last_activity: text("last_activity"),
        last_seen: now.info.last_seen.get(&friend.id).cloned().unwrap_or_default(),
        since_ms,
        place_words,
    }
}

/// Every friend as the page sees them.
pub fn people(s: &App) -> Vec<Person> {
    let live = &s.features.now.live;
    let observed: HashSet<&str> = if mine(s).is_empty() {
        HashSet::new()
    } else {
        live.observed
            .iter()
            .filter_map(|seen| {
                if seen.user_id.is_empty() {
                    s.store
                        .roster
                        .friends
                        .values()
                        .find(|friend| friend.name == seen.name)
                        .map(|friend| friend.id.as_str())
                } else {
                    Some(seen.user_id.as_str())
                }
            })
            .collect()
    };
    s.store
        .roster
        .by_name()
        .into_iter()
        .map(|friend| person(s, friend, observed.contains(friend.id.as_str())))
        .collect()
}

pub fn favorites(s: &App) -> Favorites {
    let store = &s.store.favorites;
    let account = store.friend_groups.iter().map(|group| {
        let title = [&group.display_name, &group.name, &group.key]
            .into_iter()
            .find(|title| !title.is_empty())
            .cloned()
            .unwrap_or_default();
        let ids = store.friends_by_group.get(&group.key).cloned().unwrap_or_default();
        (group.key.clone(), title, ids)
    });
    let local = store
        .local_friends
        .iter()
        .map(|(name, ids)| (format!("local:{name}"), name.clone(), ids.clone()));
    let all = store
        .friend_ids
        .iter()
        .chain(store.local_friends.values().flatten())
        .cloned()
        .collect();
    Favorites { groups: account.chain(local).collect(), all }
}

pub fn options(s: &App) -> Options {
    let prefs = &s.features.now.prefs;
    Options {
        sorts: prefs.sorts.iter().filter(|sort| !sort.is_empty()).cloned().collect(),
        selected_groups: prefs.sidebar_groups.clone(),
        group_order: prefs.group_order.clone(),
        divide_by_group: prefs.divide_by_group,
        same_instance_in_online: prefs.same_instance_in_online,
        favorites_in_online: prefs.favorites_in_online,
    }
}

/// Looks up the worlds and head counts the places on screen need.
pub fn wanted(s: &mut App) {
    let mut places: Vec<String> = s
        .store
        .roster
        .friends
        .values()
        .filter_map(|friend| friend.instance().map(str::to_owned))
        .chain(
            s.features
                .now
                .live
                .presence
                .values()
                .flat_map(|extra| [extra.place.clone(), extra.traveling_to.clone()]),
        )
        .filter(|location| is_real_instance(location))
        .collect();
    let here = here(s);
    if !here.is_empty() {
        places.push(here);
    }
    places.sort_unstable();
    places.dedup();
    info::want_worlds(s, places.iter().map(String::as_str));
    info::want_instances(s, places.iter().map(String::as_str));
    super::groups::want(s, places.iter().map(String::as_str));
    super::arrivals::load(s);
    super::decorations::want(s);
}
