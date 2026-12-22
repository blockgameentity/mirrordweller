//! Loading what the runtime store does not already hold.

use std::collections::BTreeMap;

use super::model::{entity_kind, LocalGroup, KINDS};
use crate::favorites::Kind;
use crate::state::State;
use crate::store::Load;

struct Loaded {
    groups: Vec<LocalGroup>,
    members: BTreeMap<String, Vec<String>>,
    custom: BTreeMap<String, Vec<String>>,
}

/// Reads one kind's local groups and favorites from the database.
pub fn load_local(s: &mut State, kind: Kind) {
    let local = &mut s.features.favorites.local[kind as usize];
    local.generation += 1;
    if local.load != Load::Ready {
        local.load = Load::Loading;
    }
    let generation = local.generation;
    s.backend.blocking(
        "app__favorite_local_snapshot",
        move |host| {
            let data = host.local_data();
            let snapshot = data
                .favorite_snapshot(entity_kind(kind))
                .map_err(|error| error.to_string())?;
            let order = data
                .favorite_custom_order(entity_kind(kind))
                .map_err(|error| error.to_string())?;
            let groups = snapshot
                .groups
                .into_iter()
                .map(|group| LocalGroup { id: group.id, name: group.name })
                .collect();
            let mut members: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for row in &snapshot.favorites {
                let id = row.entity_id();
                if !id.is_empty() {
                    members.entry(row.group_id.to_string()).or_default().insert(0, id.to_owned());
                }
            }
            let mut custom: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for row in &order {
                let id = row.entity_id();
                if !id.is_empty() {
                    custom.entry(row.group_id.to_string()).or_default().push(id.to_owned());
                }
            }
            Ok::<_, String>(Loaded { groups, members, custom })
        },
        move |s, result: Result<Loaded, String>, tx| {
            let local = &mut s.features.favorites.local[kind as usize];
            if local.generation != generation {
                return;
            }
            match result {
                Ok(loaded) => {
                    local.groups = loaded.groups;
                    local.members = loaded.members;
                    local.custom = loaded.custom;
                    local.load = Load::Ready;
                    super::loaded(s, kind, tx);
                }
                Err(error) => {
                    local.load = Load::Failed(error.clone());
                    s.ui.toasts.error(error);
                }
            }
        },
    );
}

/// Reads again every kind that was read before.
pub fn reload_loaded(s: &mut State) {
    for kind in KINDS {
        if s.features.favorites.local[kind as usize].load != Load::Idle {
            load_local(s, kind);
        }
    }
}
