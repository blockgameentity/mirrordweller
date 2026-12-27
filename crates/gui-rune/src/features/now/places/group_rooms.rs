//! The open instances of my groups, as places of their own on the page.

use std::collections::HashSet;
use std::rc::Rc;

use super::model::Segment;
use super::rows::{Item, Place};
use crate::i18n;
use crate::shell::{GroupRoom, group_rooms};
use crate::state::State as App;

const KEY: &str = "group-instances";

fn matches(room: &GroupRoom, query: &str) -> bool {
    query.is_empty()
        || room.world.to_lowercase().contains(query)
        || room.group.to_lowercase().contains(query)
}

/// Adds them below the friends. An instance friends are in is listed already.
pub fn add(s: &App, out: &mut Vec<Item>, query: &str, across: usize) {
    let state = &s.features.now.places;
    let query = query.trim().to_lowercase();
    let alone = state.segment == Segment::Groups && query.is_empty();
    let listed: HashSet<String> = out
        .iter()
        .flat_map(|item| match item {
            Item::Places { places, .. } => places.as_slice(),
            _ => &[],
        })
        .map(|place| place.location.clone())
        .collect();
    let here = super::here(s);
    let rooms: Vec<Place> = group_rooms(s)
        .into_iter()
        .filter(|room| !listed.contains(&room.open.location) && matches(room, &query))
        .map(|room| Place {
            key: format!("{KEY}:{}", room.open.location),
            location: room.open.location.clone(),
            friends: Vec::new(),
            here: room.open.location == here,
            in_world: false,
            room: Some(Rc::new(room)),
        })
        .collect();
    if rooms.is_empty() {
        return;
    }
    let folded = state.collapsed.contains(KEY);
    if !alone {
        out.push(Item::Heading {
            key: KEY.to_owned(),
            title: i18n::display("side_panel.group_instances"),
            count: rooms.len(),
            collapse: Some(folded),
        });
        if folded {
            return;
        }
    }
    for line in rooms.chunks(across.max(1)) {
        let key = line.first().map(|place| place.key.clone()).unwrap_or_default();
        out.push(Item::Places { key, places: line.to_vec(), across });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(s: &App) -> Vec<String> {
        let places = super::super::cache::items(s).into_iter().flat_map(|item| match item {
            Item::Places { places, .. } => places,
            _ => Vec::new(),
        });
        places.filter(|place| place.room.is_some()).map(|place| place.location).collect()
    }

    #[test]
    fn every_open_group_instance_is_on_the_page_once() {
        let mut s = App::default();
        crate::demo::fill(&mut s);
        crate::shell::demo_group_rooms(&mut s);
        let all = group_rooms(&s).len();
        assert!(all > 60);
        assert_eq!(found(&s).len(), all, "below the friends");
        s.features.now.places.segment = Segment::Groups;
        assert_eq!(found(&s).len(), all, "and on their own");
        s.features.now.places.search = rune::TextEdit::new("after dark");
        assert_eq!(found(&s).len(), 1);
        s.features.now.places.segment = Segment::Offline;
        s.features.now.places.search = rune::TextEdit::default();
        assert!(found(&s).is_empty());
    }
}
