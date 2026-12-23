//! History behaviour a user would notice.

use super::model::Entry;
use super::{name_of, refilter};
use crate::features::people::tests::{assert_table_has_room, signed_in};
use crate::state::Route;
use crate::store::Load;

fn entry(row_id: i64, kind: &str, user_id: &str, name: &str) -> Entry {
    Entry {
        row_id,
        created_at: format!("2026-03-{row_id:02}T10:00:00.000Z"),
        r#type: kind.into(),
        user_id: user_id.into(),
        display_name: name.into(),
        ..Entry::default()
    }
}

#[test]
fn a_missing_name_comes_from_the_friend_list_or_says_unknown() {
    let s = signed_in(Route::FriendLog);
    assert_eq!(name_of(&s, &entry(1, "Friend", "usr_a", "")), "Ada");
    assert_eq!(name_of(&s, &entry(2, "Friend", "usr_z", "usr_z")), "Unknown");
}

#[test]
fn a_search_matches_names_and_lists_the_newest_first() {
    let mut s = signed_in(Route::FriendLog);
    let log = &mut s.features.people.log;
    log.rows = vec![
        entry(1, "Friend", "usr_a", "Ada"),
        entry(2, "Unfriend", "usr_b", "Bea"),
        entry(3, "Unfriend", "usr_a", "Ada"),
    ];
    log.query = "ada".into();
    refilter(&mut s);
    let ids: Vec<i64> =
        (0..s.features.people.log.shown.len()).filter_map(|at| s.features.people.log.row(at)).map(|r| r.row_id).collect();
    assert_eq!(ids, [3, 1]);
}

#[test]
fn the_history_table_gets_room_for_its_rows() {
    let mut s = signed_in(Route::FriendLog);
    let log = &mut s.features.people.log;
    log.rows = vec![entry(1, "Friend", "usr_a", "Ada")];
    log.load = Load::Ready;
    refilter(&mut s);
    assert_table_has_room(s, "friend-log-table");
}

#[test]
fn a_full_history_table_lets_go_of_the_newest_entries() {
    let mut s = signed_in(Route::FriendLog);
    let log = &mut s.features.people.log;
    log.rows = (1..=5).rev().map(|n| entry(n, "Friend", "usr_a", "Ada")).collect();
    super::data::trim(log, 3);
    assert_eq!(log.rows.iter().map(|row| row.row_id).collect::<Vec<_>>(), [3, 2, 1]);
    assert_eq!(log.window_before.as_ref().map(|cursor| cursor.1), Some(4));
}
