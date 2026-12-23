//! The group's open instances, read from what the runtime pushed.

use serde_json::Value;

use super::model::{first, str_of};
use crate::location::parse_location;
use crate::state::State;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Room {
    pub location: String,
    pub world_id: String,
    pub instance_id: String,
    pub short_name: String,
    pub world_name: String,
    pub name: String,
    pub owner_id: String,
    /// The creating person's name, when the instance carries it.
    pub owner_name: String,
    /// People the instance names, as `(id, name)`.
    pub people: Vec<(String, String)>,
    pub users: u64,
    pub capacity: u64,
    pub queue: u64,
    pub age_gate: bool,
    pub calendar_entry: String,
}

impl Room {
    pub fn full(&self) -> bool {
        self.capacity > 0 && self.users >= self.capacity
    }
}

fn nested<'a>(row: &'a Value, keys: &[&str]) -> &'a str {
    match first(row, keys) {
        "" => first(&row["instance"], keys),
        found => found,
    }
}

fn number(row: &Value, keys: &[&str]) -> u64 {
    keys.iter()
        .find_map(|key| row[*key].as_u64().or_else(|| row["instance"][*key].as_u64()))
        .unwrap_or(0)
}

fn location(row: &Value) -> String {
    let direct = match first(row, &["location"]) {
        "" => first(&row["instance"], &["location"]),
        found => found,
    };
    let direct = match direct {
        "" => first(row, &["tag"]),
        found => found,
    };
    if !direct.is_empty() {
        return direct.to_owned();
    }
    let world = match nested(row, &["worldId"]) {
        "" => str_of(&row["world"], "id"),
        world => world,
    };
    let instance = nested(row, &["instanceId", "id", "name"]);
    if world.is_empty() || instance.is_empty() {
        String::new()
    } else {
        format!("{world}:{instance}")
    }
}

fn open(row: &Value) -> bool {
    row["active"].as_bool() != Some(false)
        && row["instance"]["active"].as_bool() != Some(false)
        && nested(row, &["closedAt"]).is_empty()
}

fn of(row: &Value, group: &str) -> bool {
    let named = [&row["group"], &row["instance"]["group"]]
        .iter()
        .any(|it| first(it, &["groupId", "id"]) == group);
    let owned = ["groupId", "group_id", "ownerId", "owner_id"]
        .iter()
        .any(|key| nested(row, &[key]) == group);
    named || owned || parse_location(&location(row)).group_id.as_deref() == Some(group)
}

fn owner_name(row: &Value) -> String {
    let embedded = ["ownerUser", "owner", "creatorUser", "user"]
        .iter()
        .flat_map(|key| [&row[*key], &row["instance"][*key]])
        .map(|user| first(user, &["displayName", "username"]))
        .find(|name| !name.is_empty());
    embedded.map_or_else(|| nested(row, &["ownerName", "ownerDisplayName"]).to_owned(), str::to_owned)
}

fn people(row: &Value) -> Vec<(String, String)> {
    [row, &row["instance"]]
        .iter()
        .flat_map(|it| ["users", "players", "playerList", "userList"].map(|key| &it[key]))
        .find_map(|list| list.as_array().filter(|list| !list.is_empty()))
        .into_iter()
        .flatten()
        .map(|user| {
            let id = first(user, &["id", "userId"]);
            (id.to_owned(), first(user, &["displayName", "username"]).to_owned())
        })
        .collect()
}

fn room(row: &Value) -> Option<Room> {
    let location = location(row);
    let parsed = parse_location(&location);
    if !parsed.is_real_instance {
        return None;
    }
    let world = match &row["world"] {
        Value::Null => &row["instance"]["world"],
        world => world,
    };
    let short = match nested(row, &["shortName", "secureName"]) {
        "" => parsed.short_name.clone(),
        short => short.to_owned(),
    };
    let capacity = match number(row, &["capacity"]) {
        0 => world["capacity"].as_u64().unwrap_or(0),
        capacity => capacity,
    };
    Some(Room {
        world_id: parsed.world_id.clone(),
        instance_id: parsed.instance_id.clone(),
        short_name: short,
        world_name: match str_of(world, "name") {
            "" => nested(row, &["worldName"]).to_owned(),
            name => name.to_owned(),
        },
        name: match nested(row, &["displayName"]) {
            "" => parsed.instance_name.clone(),
            name => name.to_owned(),
        },
        owner_id: nested(row, &["ownerId", "creatorUserId", "userId"]).to_owned(),
        owner_name: owner_name(row),
        people: people(row),
        users: number(row, &["userCount", "n_users", "playerCount", "occupants"]),
        capacity,
        queue: number(row, &["queueSize"]),
        age_gate: row["ageGate"].as_bool() == Some(true) || parsed.age_gate,
        calendar_entry: nested(row, &["calendarEntryId"]).to_owned(),
        location,
    })
}

/// The open instances of `group`, the one at `here` first, then the busiest.
pub fn rooms(rows: &[Value], group: &str, here: &str) -> Vec<Room> {
    let mut rooms: Vec<Room> = Vec::new();
    for row in rows.iter().filter(|row| open(row) && of(row, group)) {
        if let Some(room) = room(row) {
            if !rooms.iter().any(|it| it.location == room.location) {
                rooms.push(room);
            }
        }
    }
    rooms.sort_by_key(|room| (room.location != here, std::cmp::Reverse(room.users)));
    rooms
}

pub fn of_group(s: &State) -> Vec<Room> {
    let gv = &s.features.groupview;
    rooms(&gv.instances.rows, &gv.id, &crate::features::invites::current_location(s))
}
