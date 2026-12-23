//! Fetching what each listed room is, and what surrounds the list.

use std::collections::BTreeMap;

use serde_json::Value;

use super::instances_model::{Detail, Filters, Row, rows, sort};
use super::model::answer;
use crate::location::parse_location;
use crate::state::State;
use crate::store::{Friend, Place, Presence};


/// What the instances tab remembers.
#[derive(Debug, Clone, Default)]
pub struct Rooms {
    pub details: BTreeMap<String, Detail>,
    /// Asked for, answered or not.
    pub asked: std::collections::BTreeSet<String>,
    pub groups: BTreeMap<String, Value>,
    /// Category and vibe names by ID.
    pub categories: Vec<(String, String)>,
    pub vibes: Vec<(String, String)>,
    /// VRChat's own word and its translation, for the categories and vibes that have one.
    pub translated: BTreeMap<String, (String, String)>,

    /// Where my game is.
    pub here: String,
    /// Who else is in my room, `(user ID, name)`.
    pub present: Vec<(String, String)>,
    pub filters: Filters,
    /// Rooms whose details are unfolded.
    pub open: std::collections::BTreeSet<String>,
    /// When each friend was first seen where they are: (location, since ms).
    pub times: BTreeMap<String, (String, i64)>,
    /// Names of room creators who are not friends, empty while asked for.
    pub creators: BTreeMap<String, String>,
}


/// The room a friend is on the way to, while travelling.
#[must_use]
pub fn destination(friend: &Friend) -> Option<&str> {
    match &friend.presence {
        // `extra` is a map, which panics when indexed by a key it lacks.
        Presence::InGame(Place::Traveling) => friend.extra.get("travelingToLocation").and_then(Value::as_str),

        _ => None,
    }
}

/// `(user ID, location)` of every friend in a room or on the way to one.
fn friends(s: &State) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = s
        .store
        .roster
        .friends
        .values()
        .filter_map(|friend| {
            let location = destination(friend).or_else(|| friend.instance())?;
            (!parse_location(location).instance_id.is_empty()).then(|| (friend.id.clone(), location.to_owned()))
        })

        .collect();
    found.sort();
    found
}

/// The rooms, in order, before the filters.
#[must_use]
pub fn listed(s: &State) -> Vec<Row> {
    let wv = &s.features.worldview;
    let Some(world) = wv.world.as_ref() else {
        return Vec::new();
    };
    let mut found = rows(world, &friends(s), &wv.location, &wv.rooms.here);
    let user = s.store.session.as_ref().map(|session| &session.user);
    let verified = user.is_some_and(|user| user["ageVerified"].as_bool() == Some(true));
    let languages: Vec<String> = user
        .and_then(|user| user["tags"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|tag| tag.strip_prefix("language_"))
        .map(super::instances_model::base_language)
        .collect();
    sort(&mut found, world, &wv.rooms.details, verified, &languages);
    found
}

/// Reads where the game is, then asks about every room not asked about yet.
pub fn load(s: &mut State) {
    here(s);
    options(s);
    details(s);
}

pub fn here(s: &mut State) {
    let generation = s.features.worldview.generation;
    s.backend.blocking(
        "app__game_log_current_location",
        |host| {
            let location = host.current_log_location_snapshot().map(|it| it.location).unwrap_or_default();
            let players = if location.is_empty() {
                Value::Null
            } else {
                serde_json::to_value(host.current_player_list_snapshot("")).unwrap_or_default()
            };
            let present: Vec<(String, String)> = players["players"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|player| {
                    let id = player["userId"].as_str().filter(|id| !id.is_empty())?;
                    Some((id.to_owned(), player["displayName"].as_str().unwrap_or_default().to_owned()))
                })
                .collect();
            let runtime = serde_json::to_value(host.backend_runtime_combined_snapshot()).unwrap_or_default();
            Ok::<_, String>((location, present, times(&runtime["friendLocationTimes"])))

        },
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let Ok((location, present, times)) = result else {

                return;
            };
            let running = s.store.connection.game_running;
            let rooms = &mut s.features.worldview.rooms;
            rooms.here = if running { location } else { String::new() };
            rooms.present = present;
            // An event that already arrived is newer than this snapshot.
            if rooms.times.is_empty() {
                rooms.times = times;
            }

        },
    );
}

/// The runtime's list of `{userId, location, sinceMs}`.
#[must_use]
pub fn times(list: &Value) -> BTreeMap<String, (String, i64)> {
    let text = |it: &Value, key: &str| it[key].as_str().unwrap_or_default().to_owned();
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|it| {
            let since = it["sinceMs"].as_i64().filter(|ms| *ms > 0)?;
            Some((text(it, "userId"), (text(it, "location"), since)))
        })
        .collect()
}

fn options(s: &mut State) {

    let generation = s.features.worldview.generation;
    s.backend.call(
        "app__vrchat_instance_create_options_get",
        |host| async move { host.vrchat_remote().instance_create_options().await },
        move |s, result, _| {
            let Ok(found) = result else {
                return;
            };
            if !s.features.worldview.is(generation) {
                return;
            }
            let found = serde_json::to_value(found).unwrap_or_default();
            let pairs = |key: &str, words: &str| -> Vec<(String, String)> {
                found[key]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|it| Some((it["id"].as_str()?.to_owned(), option_label(words, it["name"].as_str()?))))
                    .collect()
            };
            let categories = pairs("categories", "category_options");
            let vibes = pairs("vibes", "vibe_options");
            let translated = [("categories", "category_options"), ("vibes", "vibe_options")]
                .iter()
                .flat_map(|(key, words)| {
                    found[*key].as_array().into_iter().flatten().filter_map(|it| {
                        let name = it["name"].as_str()?;
                        let word = translation(words, name)?;
                        Some((it["id"].as_str()?.to_owned(), (name.to_owned(), word)))
                    })
                })
                .collect();
            let rooms = &mut s.features.worldview.rooms;
            rooms.translated = translated;

            rooms.categories = categories;
            rooms.vibes = vibes;
        },
    );
}

/// Asks about the rooms not asked about yet. Called again as friends move.
pub fn details(s: &mut State) {
    let fresh: Vec<String> = listed(s)
        .into_iter()
        .map(|row| row.location)
        .filter(|location| !s.features.worldview.rooms.asked.contains(location))
        .take(40)
        .collect();
    for location in fresh {
        detail(s, location);
    }
}

pub fn detail(s: &mut State, location: String) {
    let generation = s.features.worldview.generation;
    let parsed = parse_location(&location);
    if parsed.world_id.is_empty() || parsed.instance_id.is_empty() {
        return;
    }
    s.features.worldview.rooms.asked.insert(location.clone());
    if let Some(user) = parsed.user_id.clone() {
        creator(s, user);
    }

    if let Some(group) = parsed.group_id.clone() {
        group_name(s, group);
    }
    let (world, instance) = (parsed.world_id, parsed.instance_id);
    s.backend.call(
        "app__vrchat_instance_get",
        move |host| async move { host.vrchat_remote().instance_get(world, instance).await },
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let Ok(raw) = result.and_then(|r| answer(r.status, &r.data)) else {
                return;
            };
            s.store.closed.learn(&raw);
            let detail = Detail { raw };
            let owner = detail.text("ownerId").to_owned();
            s.features.worldview.rooms.details.insert(location, detail);
            creator(s, owner);

        },
    );
}

/// Fetches the name of a room's creator once, unless it is already known.
fn creator(s: &mut State, user: String) {
    let known = !user.starts_with("usr_")
        || user == s.store.me()
        || s.store.roster.friends.contains_key(&user)
        || s.features.worldview.rooms.creators.contains_key(&user);
    if known {
        return;
    }
    s.features.worldview.rooms.creators.insert(user.clone(), String::new());
    let generation = s.features.worldview.generation;
    let asked = user.clone();
    s.backend.call(
        "app__vrchat_user_get",
        move |host| async move {
            let response = host.get_user_via_cache(asked, false, false, Some(false)).await;
            let response = response.map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, result: Result<Value, String>, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            if let Some(name) = result.ok().as_ref().and_then(|user| user["displayName"].as_str()) {
                s.features.worldview.rooms.creators.insert(user, name.to_owned());
            }
        },
    );
}

fn group_name(s
: &mut State, group: String) {
    let rooms = &mut s.features.worldview.rooms;
    if rooms.groups.contains_key(&group) {
        return;
    }
    rooms.groups.insert(group.clone(), Value::Null);
    let id = group.clone();
    let generation = s.features.worldview.generation;
    s.backend.call(
        "app__vrchat_group_profile_get",
        move |host| async move {
            let input = serde_json::from_value(serde_json::json!({ "groupId": id, "includeRoles": false }))
                .map_err(|error| error.to_string())?;
            host.groups().get(input).await.map_err(|error| error.to_string())
        },
        move |s, result: Result<_, String>, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let Ok(json) = result.and_then(|r| answer(r.status, &r.data)) else {
                return;
            };
            s.features.worldview.rooms.groups.insert(group, json);
        },
    );
}

/// VRChat's name for a category or vibe, with its translation when it differs.
#[must_use]
pub fn option_label(group: &str, name: &str) -> String {
    translation(group, name).map_or_else(|| name.to_owned(), |word| format!("{name} ({word})"))
}

/// The translation of a category or vibe, when there is one that says something else.
fn translation(group: &str, name: &str) -> Option<String> {

    let slug: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let key = format!("dialog.new_instance.{group}.{}", slug.join("_"));
    crate::i18n::translate(&key)?;
    Some(crate::i18n::display(&key)).filter(|word| !word.eq_ignore_ascii_case(name))
}

