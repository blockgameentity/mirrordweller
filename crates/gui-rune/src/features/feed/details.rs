//! Opening a row, and loading what its details show.

use std::collections::HashMap;

use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use super::control;
use super::row::Row;
use crate::features::invites::vrchat_json;
use crate::location::parse_location;
use crate::state::State;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct World {
    pub name: String,
    pub thumbnail: String,
}

pub type Worlds = HashMap<String, World>;

/// The row with this id, in the main list or a column.
pub fn find(s: &State, column: Option<&str>, row_id: &str) -> Option<Row> {
    control::stream(s, column)?.rows.iter().find(|row| row.id() == row_id).cloned()
}

pub fn toggle(s: &mut State, row_id: &str) {
    if s.features.feed.expanded.remove(row_id) {
        return;
    }
    s.features.feed.expanded.insert(row_id.to_owned());
    if let Some(row) = find(s, None, row_id) {
        for location in [row.location.as_str(), row.previous_location.as_str()] {
            load_world(s, &parse_location(location).world_id);
        }
        super::avatar::lookup(s, &row);
    }
}

fn load_world(s: &mut State, world_id: &str) {
    if world_id.is_empty() || s.features.feed.worlds.contains_key(world_id) {
        return;
    }
    let id = world_id.to_owned();
    s.features.feed.worlds.insert(id.clone(), World::default());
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
            // The picture is a decoration: without it the name still shows.
            let Ok(world) = result else { return };
            let text = |key: &str| world[key].as_str().unwrap_or_default().to_owned();
            let thumbnail = match text("thumbnailImageUrl") {
                url if url.is_empty() => text("imageUrl"),
                url => url,
            };
            s.features.feed.worlds.insert(id, World { name: text("name"), thumbnail });
        },
    );
}
