//! Tests for the columns view's row selection and density.

use super::*;
use crate::state::EntryRow;

fn row(kind: &str) -> EntryRow {
    EntryRow {
        primary: "Ada".to_owned(),
        secondary: "is online".to_owned(),
        meta: "now".to_owned(),
        kind: kind.to_owned(),
    }
}

#[test]
fn a_column_shows_only_the_types_it_names() {
    let mut state = State::default();
    state.feed_rows = vec![row("GPS"), row("Online"), row("Bio"), row("Offline")];
    let presence = crate::feedcolumns::default_config().remove(3);
    let rows = rows_for(&state, &presence);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|entry| entry.kind != "GPS"));
    // A column with every type shows every row.
    let favorites = crate::feedcolumns::default_config().remove(0);
    assert_eq!(rows_for(&state, &favorites).len(), 4);
    // No rows at all is the empty pane, not an error.
    let mut empty = State::default();
    empty.feed_rows = Vec::new();
    assert!(rows_for(&empty, &favorites).is_empty());
}

#[test]
fn the_density_follows_the_stored_preference() {
    let mut state = State::default();
    assert_eq!(density_of(&state), Density::Compact);
    state.feed_column_density = "dense".to_owned();
    assert_eq!(density_of(&state), Density::Dense);
    state.feed_column_density = "nonsense".to_owned();
    assert_eq!(density_of(&state), Density::Compact);
}

#[test]
fn the_view_builds_with_the_defaults_and_with_saved_columns() {
    let p = crate::theme::palette(true);
    let mut state = State::default();
    state.feed_rows = vec![row("GPS"), row("Online")];
    // With no saved columns the four presets are drawn.
    let _ = columns(&state, &p);
    // A saved layout wins, even a single column.
    let mut one = crate::feedcolumns::default_config().remove(1);
    one.title = "Mine".to_owned();
    state.feed_columns = vec![one];
    let _ = columns(&state, &p);
    // An empty feed draws empty panes rather than panicking.
    state.feed_rows = Vec::new();
    let _ = columns(&state, &p);
}
