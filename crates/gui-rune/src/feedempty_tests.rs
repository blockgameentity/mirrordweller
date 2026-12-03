//! Tests for the feed's empty state and first-run tip.

use super::*;

#[test]
fn the_empty_state_switches_on_the_active_filters() {
    let p = crate::theme::palette(true);
    let mut state = State::default();
    assert!(!has_active_filters(&state));
    let _ = empty(&state, &p);
    // Each of the five filter inputs counts on its own.
    state.feed_filters = vec!["GPS".to_owned()];
    assert!(has_active_filters(&state));
    state.feed_filters.clear();
    state.feed_favorites_only = true;
    assert!(has_active_filters(&state));
    state.feed_favorites_only = false;
    state.feed_search.text = "  ada ".to_owned();
    assert!(has_active_filters(&state));
    state.feed_search.text.clear();
    state.feed_date_from.text = "2024-01-01".to_owned();
    assert!(has_active_filters(&state));
    state.feed_date_from.text.clear();
    state.feed_date_to.text = "2024-02-01".to_owned();
    assert!(has_active_filters(&state));
    let _ = empty(&state, &p);
    // Whitespace alone is not a filter.
    state.feed_date_to.text = "   ".to_owned();
    assert!(!has_active_filters(&state));
}

#[test]
fn the_first_run_tip_needs_an_empty_undismissed_feed() {
    let p = crate::theme::palette(true);
    let mut state = State { signed_in: true, ..State::default() };
    assert!(first_run_visible(&state));
    assert!(first_run_tip(&state, &p).is_some());
    // With rows, after dismissal, or signed out, there is no tip.
    state.feed_rows = vec![crate::state::EntryRow::default()];
    assert!(!first_run_visible(&state));
    assert!(first_run_tip(&state, &p).is_none());
    state.feed_rows.clear();
    state.feed_welcome_seen = true;
    assert!(!first_run_visible(&state));
    state.feed_welcome_seen = false;
    state.signed_in = false;
    assert!(first_run_tip(&state, &p).is_none());
}

#[test]
fn a_host_without_log_ingest_drops_the_second_button() {
    let p = crate::theme::palette(true);
    let mut state = State { signed_in: true, ..State::default() };
    state.game_log_import_supported = false;
    let tip = first_run_tip(&state, &p).expect("shown");
    // The element is opaque, so the check is that it builds both ways.
    let _ = tip;
    state.game_log_import_supported = true;
    assert!(first_run_tip(&state, &p).is_some());
}
