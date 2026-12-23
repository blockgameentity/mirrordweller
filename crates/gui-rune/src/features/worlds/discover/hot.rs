//! Where people are right now: instance lists folded into worlds.

use std::collections::HashMap;

use serde_json::Value;

use super::model::{number, text};
use crate::features::invites::field;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::store::{Friend, Load};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HotWorld {
    pub id: String,
    pub name: String,
    pub author: String,
    pub image: String,
    pub thumbnail: String,
    pub description: String,
    pub users: i64,
    pub instances: usize,
}

/// One of the two lists, kept once loaded.
#[derive(Debug, Clone, Default)]
pub struct Feed {
    pub worlds: Vec<HotWorld>,
    pub load: Load,
    pub seq: u64,
    /// Friends seen in each world lately.
    pub visited: HashMap<String, i64>,
}

#[derive(Debug, Clone, Default)]
pub struct Hot {
    /// Showing "discover" and not "active".
    pub discover: bool,
    pub feeds: [Feed; 2],
}

impl Hot {
    pub fn feed(&self) -> &Feed {
        &self.feeds[usize::from(self.discover)]
    }
}

/// Instances summed by world, the fullest first.
pub fn fold(instances: &[Value]) -> Vec<HotWorld> {
    let mut worlds: Vec<HotWorld> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for instance in instances {
        let Some(world) = instance.get("world") else { continue };
        let id = field(world, "id");
        if id.is_empty() {
            continue;
        }
        let index = *at.entry(id.clone()).or_insert_with(|| {
            worlds.push(HotWorld {
                id,
                name: field(world, "name"),
                author: field(world, "authorName"),
                image: field(world, "imageUrl"),
                thumbnail: field(world, "thumbnailImageUrl"),
                description: text(world, "description").to_owned(),
                ..HotWorld::default()
            });
            worlds.len() - 1
        });
        let count = match number(instance, "userCount") {
            0 => number(instance, "n_users"),
            count => count,
        };
        worlds[index].users += count;
        worlds[index].instances += 1;
    }
    worlds.sort_by_key(|world| std::cmp::Reverse(world.users));
    worlds
}

/// Friends who are in this world at the moment.
pub fn friends_in<'a>(s: &'a State, world: &str) -> Vec<&'a Friend> {
    s.store
        .roster
        .by_name()
        .into_iter()
        .filter(|friend| {
            friend.instance().is_some_and(|tag| {
                let location = parse_location(tag);
                location.is_real_instance && location.world_id == world
            })
        })
        .collect()
}

/// Loads the list on screen; `again` asks even if it is already here.
pub fn load(s: &mut State, again: bool) {
    let hot = &mut s.features.worlds.discover.hot;
    let mode = hot.discover;
    let feed = &mut hot.feeds[usize::from(mode)];
    if feed.load == Load::Loading || (feed.load == Load::Ready && !again) {
        return;
    }
    feed.load = Load::Loading;
    feed.seq += 1;
    let seq = feed.seq;
    let name = if mode {
        "app__vrchat_instances_discover_get"
    } else {
        "app__vrchat_instances_active_get"
    };
    s.backend.call(
        name,
        move |host| async move {
            let remote = host.vrchat_remote();
            let rows = if mode {
                remote.discover_instances().await
            } else {
                remote.active_instances().await
            };
            let rows = rows.map_err(|error| error.to_string())?;
            let rows = serde_json::to_value(rows).map_err(|error| error.to_string())?;
            let worlds = fold(rows.as_array().map_or(&[][..], Vec::as_slice));
            let ids = worlds.iter().map(|world| world.id.clone()).collect();
            // The page is still worth showing without the visit counts.
            let visited: HashMap<String, i64> = host
                .local_data()
                .world_recent_friend_counts(ids)
                .unwrap_or_default()
                .into_iter()
                .map(|row| (row.world_id, row.friend_count))
                .collect();
            Ok::<_, String>((worlds, visited))
        },
        move |s, result, _tx| {
            let feed = &mut s.features.worlds.discover.hot.feeds[usize::from(mode)];
            if feed.seq != seq {
                return;
            }
            match result {
                Ok((worlds, visited)) => {
                    feed.worlds = worlds;
                    feed.visited = visited;
                    feed.load = Load::Ready;
                }
                Err(error) => {
                    feed.load = Load::Failed(error);
                    s.ui.toasts.error(i18n::display("view.search.toast.failed_to_load_hot_worlds"));
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn instances_of_a_world_are_summed_and_ranked() {
        let rows = [
            json!({ "world": { "id": "wrld_a", "name": "A" }, "userCount": 3 }),
            json!({ "world": { "id": "wrld_b", "name": "B" }, "n_users": 9 }),
            json!({ "world": { "id": "wrld_a", "name": "A" }, "userCount": 4 }),
            json!({ "userCount": 100 }),
        ];
        let worlds = fold(&rows);
        assert_eq!(worlds.len(), 2);
        assert_eq!((worlds[0].id.as_str(), worlds[0].users), ("wrld_b", 9));
        assert_eq!((worlds[1].users, worlds[1].instances), (7, 2));
    }
}
