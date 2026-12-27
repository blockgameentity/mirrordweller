//! Moderation behaviour a user would notice.

use serde_json::json;

use super::{data, refilter};
use crate::features::people::tests::{assert_table_has_room, signed_in};
use crate::state::Route;

#[test]
fn rows_are_newest_first_and_follow_the_type_filter() {
    let mut s = signed_in(Route::Moderation);
    s.features.people.moderation.rows = data::rows(&json!({ "rows": [
        { "id": "1", "type": "mute", "targetDisplayName": "Ada", "created": "2026-01-01T00:00:00Z" },
        { "id": "2", "type": "block", "targetDisplayName": "Bea", "created": "2026-02-01T00:00:00Z" },
    ]}));
    refilter(&mut s);
    let ids = |s: &crate::state::State| -> Vec<String> {
        let m = &s.features.people.moderation;
        (0..m.shown.len()).filter_map(|at| m.row(at)).map(|r| r.id.clone()).collect()
    };
    assert_eq!(ids(&s), ["2", "1"]);
    s.features.people.moderation.types = vec!["mute".into()];
    refilter(&mut s);
    assert_eq!(ids(&s), ["1"]);
}

#[test]
fn hiding_a_type_leaves_the_others_and_never_shows_all_again() {
    let left = super::menu::without(&[], "mute");
    assert_eq!(left.len(), crate::moderation::TYPES.len() - 1);
    assert!(!left.iter().any(|kind| kind == "mute"));
    assert!(super::menu::without(&["mute".to_owned()], "mute").is_empty());
}

#[test]
fn the_moderation_table_gets_room_for_its_rows() {
    let mut s = signed_in(Route::Moderation);
    s.features.people.moderation.rows = data::rows(&json!({ "rows": [
        { "id": "1", "type": "mute", "targetDisplayName": "Ada", "created": "2026-01-01T00:00:00Z" },
    ]}));
    refilter(&mut s);
    assert_table_has_room(s, "moderation-table");
}

#[test]
fn moderations_are_narrowed_by_the_day_they_were_made() {
    // Noon UTC is the same calendar day in all but the outermost time zones.
    let made = "2026-03-05T12:00:00.000Z";
    assert!(super::within(made, "", ""));
    assert!(super::within(made, "2026-03-05", "2026-03-05"));
    assert!(super::within(made, "2026-03-01", ""));
    assert!(!super::within(made, "2026-03-06", ""));
    assert!(!super::within(made, "", "2026-03-04"));
    assert!(!super::within("", "2026-03-01", ""));
}
