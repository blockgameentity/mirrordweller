//! What to call the world and the group of a row. Ids are never shown: names
//! come from the row, or are looked up.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use super::control;
use super::row::Row;
use crate::features::now::info;
use crate::location::parse_location;
use crate::state::State;

/// Lookups started for one batch of rows.
const BATCH: usize = 100;

/// Group names by id; empty while asked for, or when it could not be read.
pub type Groups = HashMap<String, String>;

/// A recorded name, unless it is really an id or a location.
fn usable(name: &str) -> Option<&str> {
    let name = name.trim();
    let id = ["wrld_", "wld_", "grp_", "usr_"].iter().any(|mark| name.contains(mark));
    (!name.is_empty() && !id).then_some(name)
}

/// The name of the world at `location`, when known. The row's own record
/// speaks for the row's own location only.
pub fn world(s: &State, row: &Row, location: &str) -> Option<String> {
    let recorded = (location == row.location).then_some(row.world_name.as_str());
    if let Some(name) = recorded.and_then(usable) {
        return Some(name.to_owned());
    }
    let id = parse_location(location).world_id;
    let known = s.features.now.info.world(&id);
    known.and_then(|world| usable(&world.name)).map(str::to_owned)
}

pub fn group(s: &State, row: &Row, location: &str) -> Option<String> {
    let recorded = (location == row.location).then_some(row.group_name.as_str());
    if let Some(name) = recorded.and_then(usable) {
        return Some(name.to_owned());
    }
    let id = parse_location(location).group_id?;
    let shared = s.features.now.info.groups.get(&id).and_then(Option::as_ref);
    shared
        .map(|group| group.name.as_str())
        .and_then(usable)
        .or_else(|| s.features.feed.groups.get(&id).map(String::as_str).and_then(usable))
        .map(str::to_owned)
}

/// Asks for the names that the rows of a list are missing.
pub fn resolve(s: &mut State, column: Option<&str>) {
    let Some(stream) = control::stream(s, column) else { return };
    let mut worlds = HashSet::new();
    let mut groups = HashSet::new();
    for item in &stream.rows {
        for location in [item.location.as_str(), item.previous_location.as_str()] {
            let parsed = parse_location(location);
            let id = parsed.world_id;
            if id.starts_with("wrld_")
                && worlds.len() < BATCH
                && world(s, item, location).is_none()
                && !s.features.now.info.worlds.contains_key(&id)
            {
                worlds.insert(id);
            }
            if let Some(id) = parsed.group_id.filter(|id| !id.is_empty()) {
                if groups.len() < BATCH
                    && group(s, item, location).is_none()
                    && !s.features.feed.groups.contains_key(&id)
                {
                    groups.insert(id);
                }
            }
        }
    }
    for id in worlds {
        info::load_world(s, id);
    }
    for id in groups {
        load_group(s, id);
    }
}

fn load_group(s: &mut State, id: String) {
    s.features.feed.groups.insert(id.clone(), String::new());
    let input = json!({ "groupId": id, "includeRoles": false });
    s.backend.call(
        "app__vrchat_group_get",
        move |host| async move {
            let input = serde_json::from_value(input).map_err(|error| error.to_string())?;
            let response = host.groups().get(input).await.map_err(|error| error.to_string())?;
            crate::features::invites::vrchat_json(Ok::<_, String>(response))
        },
        move |s, result: Result<Value, String>, _tx| {
            // Without the name the access type still says what the place is.
            let Ok(found) = result else { return };
            let name = found["name"].as_str().unwrap_or_default().to_owned();
            s.features.feed.groups.insert(id, name);
        },
    );
}
