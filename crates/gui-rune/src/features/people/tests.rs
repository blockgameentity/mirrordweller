//! What the three pages do with what the runtime tells them.

use std::collections::HashMap;

use rune::{Cx, El, Env, Runtime, col, row};
use rune_kit::SortDir;
use serde_json::json;

use super::list::layout::Friends;
use super::{host, list, log};
use crate::ui::table_layout::kit;
use crate::state::{Route, State};
use crate::store::{Friend, Load, Session};

pub fn signed_in(route: Route) -> State {
    let mut s = State { route, signed_in: true, ..State::default() };
    s.store.session = Some(Session { user_id: "usr_me".into(), ..Session::default() });
    s.store.roster.load = Load::Ready;
    s.features.people.list.owner = "usr_me".into();
    s.features.people.log.owner = "usr_me".into();
    s.features.people.moderation.owner = "usr_me".into();
    for (id, name, number) in [("usr_a", "Ada", 1), ("usr_b", "Bea", 2), ("usr_c", "Cy", 3)] {
        let record = json!({ "id": id, "displayName": name, "$friendNumber": number });
        s.store.roster.friends.insert(id.into(), Friend::from_values(id, &record, None));
    }
    s
}

fn names(s: &State) -> Vec<String> {
    let list = &s.features.people.list;
    (0..list.shown.len()).filter_map(|at| list.row(at)).map(|r| r.name.clone()).collect()
}

#[test]
fn the_list_starts_newest_friend_first_and_search_narrows_it() {
    let mut s = signed_in(Route::FriendList);
    list::open(&mut s);
    assert_eq!(names(&s), ["Cy", "Bea", "Ada"]);
    s.features.people.list.search = rune::TextEdit::new("be".to_owned());
    list::refilter(&mut s);
    assert_eq!(names(&s), ["Bea"]);
}

#[test]
fn a_friend_hidden_by_the_search_is_not_unfriended_with_the_selection() {
    let mut s = signed_in(Route::FriendList);
    list::open(&mut s);
    list::toggle_selected(&mut s, "usr_a");
    list::toggle_selected(&mut s, "usr_b");
    s.features.people.list.search = rune::TextEdit::new("bea".to_owned());
    list::refilter(&mut s);
    let selected: Vec<&String> = s.features.people.list.selected.iter().collect();
    assert_eq!(selected, ["usr_b"]);
}

#[test]
fn a_stored_layout_is_restored_and_only_changes_are_written_back() {
    let mut s = signed_in(Route::FriendList);
    list::open(&mut s);
    kit::save(Friends, &mut s);
    assert!(!s.backend.calls().contains(&"storage_set"), "nothing is written before it was read");
    let stored = r#"{"sorting":[{"id":"friendNumber","desc":false}],"columnVisibility":{"rank":false}}"#;
    kit::apply(Friends, &mut s, Some(stored));
    assert_eq!(names(&s), ["Ada", "Bea", "Cy"]);
    assert!(s.features.people.list.grid.table.is_column_hidden("rank"));
    kit::save(Friends, &mut s);
    assert!(!s.backend.calls().contains(&"storage_set"));
    s.features.people.list.grid.table.set_sort("friendNumber", SortDir::Descending);
    kit::save(Friends, &mut s);
    assert!(s.backend.calls().contains(&"storage_set"));
}

#[test]
fn switching_account_forgets_the_selection_but_keeps_the_columns() {
    let mut s = signed_in(Route::FriendList);
    list::open(&mut s);
    list::toggle_selected(&mut s, "usr_a");
    s.features.people.list.grid.table.set_column_hidden("rank", true);
    let next = list::State::for_account("usr_other".into(), &s.features.people.list);
    assert!(next.selected.is_empty());
    assert!(next.grid.table.is_column_hidden("rank"));
}

#[test]
fn a_stale_friends_answer_keeps_the_error_on_screen() {
    let mut s = signed_in(Route::FriendList);
    host::apply_baseline(&mut s, &json!({ "stale": true, "detail": "Signed out" }));
    assert_eq!(s.store.roster.load, Load::Failed("Signed out".into()));
}

#[test]
fn hiding_unfriends_is_read_from_the_settings() {
    let rows = HashMap::from([("config:vrcx_hideunfriends".to_owned(), "true".to_owned())]);
    assert!(host::Prefs::from_rows(&rows).hide_unfriends);
}

/// The page and its actions without the shell around them.
fn alone(s: &State, _cx: &mut Cx<State>) -> El {
    let k = crate::ui::kit(s);
    let mut layer = Vec::new();
    let feature = &super::FEATURE;
    let actions = (feature.actions)(s, &k, &mut layer, s.route);
    let page = (feature.page)(s, &k, &mut layer, s.route).expect("a people route");
    let frame = col()
        .key("root")
        .w_full()
        .h_full()
        .child(row().w_full().children(actions))
        .child(page.w_full().grow(1.0).min_h(0.0));
    rune_kit::root(frame, layer)
}

#[test]
fn every_page_draws_in_a_small_window() {
    for route in [Route::FriendList, Route::FriendLog, Route::Moderation] {
        let mut s = signed_in(route);
        list::open(&mut s);
        log::open(&mut s);
        let mut runtime = Runtime::new(s, alone, (640.0, 480.0), Env::new(true, 1.0));
        runtime.frame(0.0);
    }
}

#[test]
fn friends_who_arrive_after_the_page_opened_get_their_details_read() {
    let mut s = signed_in(Route::FriendList);
    let friends = std::mem::take(&mut s.store.roster.friends);
    list::open(&mut s);
    assert!(!s.backend.calls().contains(&"friend_list_details"));
    s.store.roster.friends = friends;
    list::roster_changed(&mut s);
    list::roster_changed(&mut s);
    let reads = s.backend.calls().iter().filter(|call| **call == "friend_list_details").count();
    assert_eq!(reads, 1);
}

/// A table left to size itself inside its box draws no rows at all.
pub fn assert_table_has_room(s: State, key: &str) {
    let mut runtime = Runtime::new(s, alone, (640.0, 480.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    let (rect, _) = runtime.presented(key).unwrap_or_else(|| panic!("{key} is not drawn"));
    assert!(rect[3] > 100.0, "{key} is {} pt tall", rect[3]);
}

#[test]
fn the_friend_table_gets_room_for_its_rows() {
    let mut s = signed_in(Route::FriendList);
    list::open(&mut s);
    assert_table_has_room(s, "friend-table");
}
