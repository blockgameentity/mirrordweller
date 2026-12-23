//! World and group names for entries recorded without one.

use std::collections::BTreeSet;

use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use super::model;
use crate::features::invites::vrchat_json;
use crate::location::parse_location;
use crate::state::State;

/// The most worlds asked about after one read.
const AT_ONCE: usize = 30;

/// A world's name: the recorded one, a looked-up one, or its id.
pub fn world(s: &State, recorded: &str, world_id: &str) -> String {
    let recorded = recorded.trim();
    if !recorded.is_empty() && recorded != world_id {
        return recorded.to_owned();
    }
    s.features
        .sessions
        .worlds
        .get(world_id)
        .filter(|name| !name.is_empty())
        .cloned()
        .unwrap_or_else(|| world_id.to_owned())
}

/// Looks up the worlds on screen that have no name.
pub fn resolve(s: &mut State) {
    resolve_groups(s);
    let slice = &s.features.sessions;
    let mut missing = BTreeSet::new();
    for session in &slice.sessions {
        if session.world_name.trim().is_empty() {
            missing.insert(parse_location(&session.location).world_id);
        }
    }
    for row in &slice.rows {
        let placed = matches!(row.r#type.as_str(), "Location" | "PortalSpawn");
        if placed && row.world_name.as_deref().unwrap_or_default().trim().is_empty() {
            missing.insert(model::world_id(row));
        }
    }
    let missing: Vec<String> = missing
        .into_iter()
        .filter(|id| id.starts_with("wrld_") && !slice.worlds.contains_key(id))
        .take(AT_ONCE)
        .collect();
    for id in missing {
        s.features.sessions.worlds.insert(id.clone(), String::new());
        let asked = id.clone();
        s.backend.call(
            "app__world_get",
            move |host| async move {
                vrchat_json(
                    host.local_data()
                        .world_get(WorldGetInput { world_id: asked, force: false, full: false })
                        .await,
                )
            },
            move |s, result, _tx| {
                // Without an answer the id stays, which still identifies the world.
                let Ok(world) = result else { return };
                if let Some(name) = world["name"].as_str() {
                    s.features.sessions.worlds.insert(id, name.to_owned());
                    s.features.sessions.revision += 1;
                }
            },
        );
    }
}

/// A group's name: the recorded one, else a looked-up one, else nothing.
pub fn group(s: &State, recorded: &str, location: &str) -> String {
    let recorded = recorded.trim();
    if !recorded.is_empty() {
        return recorded.to_owned();
    }
    let id = parse_location(location).group_id.unwrap_or_default();
    s.features.sessions.groups.get(&id).cloned().unwrap_or_default()
}

fn resolve_groups(s: &mut State) {
    let slice = &s.features.sessions;
    let visits = slice
        .sessions
        .iter()
        .filter(|session| session.group_name.trim().is_empty())
        .map(|session| session.location.as_str());
    let rows = slice
        .rows
        .iter()
        .filter(|row| row.group_name.as_deref().unwrap_or_default().trim().is_empty())
        .filter_map(|row| row.location.as_deref());
    let missing: BTreeSet<String> = visits
        .chain(rows)
        .filter_map(|location| parse_location(location).group_id)
        .filter(|id| !id.is_empty() && !slice.groups.contains_key(id))
        .collect();
    for id in missing.into_iter().take(AT_ONCE) {
        s.features.sessions.groups.insert(id.clone(), String::new());
        let input = serde_json::json!({ "groupId": id, "includeRoles": false });
        s.backend.call(
            "app__vrchat_group_get",
            move |host| async move {
                let input = serde_json::from_value(input).map_err(|error| error.to_string())?;
                vrchat_json(host.groups().get(input).await)
            },
            move |s, result, _tx| {
                let Ok(group) = result else { return };
                if let Some(name) = group["name"].as_str() {
                    s.features.sessions.groups.insert(id, name.to_owned());
                    s.features.sessions.revision += 1;
                }
            },
        );
    }
}
