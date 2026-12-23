//! Opening a row, and loading what its details show.

use super::control;
use super::row::Row;
use crate::features::now::info;
use crate::location::parse_location;
use crate::state::State;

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
        // The pictures need the world itself, even when the row named it.
        for location in [row.location.as_str(), row.previous_location.as_str()] {
            let id = parse_location(location).world_id;
            if id.starts_with("wrld_") && !s.features.now.info.worlds.contains_key(&id) {
                info::load_world(s, id);
            }
        }
        super::avatar::lookup(s, &row);
    }
}
