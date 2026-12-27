//! The three pages, driven at the smallest window size.

use rune::{Cx, El, Env, Runtime, TextEdit};
use serde_json::json;
use vrcx_0_contracts::browse_history::{BrowseHistoryEntityKind, BrowseHistoryItemOutput};

use super::discover::hot::HotWorld;
use super::visited::day::Activity;
use super::visit::{Details, Player, Stay};
use super::visited::model::Visit;
use super::FEATURE;
use crate::searchsizes::Tab;
use crate::state::{Route, State};
use crate::store::{Load, Session};

/// The smallest window with the dock open leaves about this for a page.
const SIZE: (f32, f32) = (560.0, 560.0);
const ROUTES: [Route; 3] = [Route::InstanceHistory, Route::Search, Route::BrowseHistory];

fn draw<const R: u8>(s: &State, _: &mut Cx<State>) -> El {
    let route = ROUTES[usize::from(R)];
        let k = rune_kit::Kit::neutral(true);
        let mut layer = Vec::new();
        let page = (FEATURE.page)(s, &k, &mut layer, route).unwrap_or_else(rune::el);
        let actions = (FEATURE.actions)(s, &k, &mut layer, route);
        (FEATURE.overlays)(s, &k, &mut layer);
        rune::col()
            .w_full()
            .h_full()
            .child(rune::row().children(actions))
            .child(page.grow(1.0).min_h(0.0))
            .children(layer)
}

fn frame(state: State, route: Route, size: (f32, f32)) -> Runtime<State> {
    let view: fn(&State, &mut Cx<State>) -> El = match route {
        Route::InstanceHistory => draw::<0>,
        Route::Search => draw::<1>,
        _ => draw::<2>,
    };
    let mut runtime = Runtime::new(state, view, size, Env::new(true, 1.0));
    // The pages measure themselves, so a second frame lays out to the width.
    runtime.frame(0.0);
    runtime.frame(0.1);
    runtime.frame(0.2);
    runtime
}

fn press(runtime: &mut Runtime<State>, key: &str) {
    let (x, y) = runtime.find(key).unwrap_or_else(|| panic!("{key} is not on screen"));
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.frame(0.3);
    runtime.frame(0.4);
}

fn state() -> State {
    State::default()
}

fn visit(at: &str, location: &str, name: &str) -> Visit {
    Visit {
        created_at: at.to_owned(),
        location: location.to_owned(),
        world_name: name.to_owned(),
        time: 600_000,
        ..Visit::default()
    }
}

fn visited() -> State {
    let mut s = state();
    let page = &mut s.features.worlds.visited;
    page.load = Load::Ready;
    page.rows = vec![
        visit("2026-03-05T10:00:00Z", "wrld_a:1", "Great Pug"),
        visit("2026-03-04T10:00:00Z", "wrld_b:2", "Black Cat"),
    ];
    s
}

#[test]
fn a_visit_opens_its_details_and_back_returns() {
    let mut runtime = frame(visited(), Route::InstanceHistory, SIZE);
    press(&mut runtime, "visit-open-wrld_a:1-2026-03-05T10:00:00Z");
    assert!(runtime.state.features.worlds.visited.details.is_some());
    press(&mut runtime, "visit-back");
    assert!(runtime.state.features.worlds.visited.details.is_none());
}

#[test]
fn deleting_a_visit_asks_first() {
    let mut runtime = frame(visited(), Route::InstanceHistory, SIZE);
    press(&mut runtime, "visit-more-wrld_a:1-2026-03-05T10:00:00Z");
    press(&mut runtime, "visit-delete");
    let asked = runtime.state.ui.confirm.as_ref().expect("a question");
    assert!(asked.detail.starts_with("Great Pug"), "{}", asked.detail);
    assert_eq!(runtime.state.features.worlds.visited.rows.len(), 2);
}

#[test]
fn a_wide_window_shows_the_list_beside_the_details() {
    let mut runtime = frame(visited(), Route::InstanceHistory, (900.0, 560.0));
    assert!(runtime.find("visit-copy").is_none());
    press(&mut runtime, "visit-open-wrld_b:2-2026-03-04T10:00:00Z");
    assert!(runtime.find("visit-open-wrld_a:1-2026-03-05T10:00:00Z").is_some());
    assert!(runtime.find("visit-copy").is_some());
}

#[test]
fn day_mode_draws_its_chart_and_controls() {
    let mut s = visited();
    s.features.worlds.visited.day_mode = true;
    s.features.worlds.visited.day.load = Load::Ready;
    s.features.worlds.visited.day.days_load = Load::Ready;
    let runtime = frame(s, Route::InstanceHistory, SIZE);
    assert!(runtime.find("visited-day-button").is_some());
    assert!(runtime.find("visited-collapse").is_some());
}

fn viewed(id: &str, title: &str) -> BrowseHistoryItemOutput {
    BrowseHistoryItemOutput {
        entity_kind: BrowseHistoryEntityKind::World,
        entity_id: id.to_owned(),
        title: title.to_owned(),
        image_url: String::new(),
        first_viewed_at: "2026-03-01T10:00:00Z".to_owned(),
        last_viewed_at: "2026-03-05T10:00:00Z".to_owned(),
        view_count: 2,
    }
}

#[test]
fn recently_viewed_lists_and_removes() {
    let mut s = state();
    s.store.session = Some(Session { user_id: "usr_me".into(), ..Session::default() });
    s.features.worlds.recent.load = Load::Ready;
    s.features.worlds.recent.items = vec![viewed("wrld_a", "Great Pug")];
    let mut runtime = frame(s, Route::BrowseHistory, SIZE);
    assert!(runtime.find("recent-open-wrld_a").is_some());
    press(&mut runtime, "recent-remove-wrld_a");
    assert!(runtime.state.backend.calls().contains(&"app__browse_history_delete"));
}

fn searching(tab: Tab, rows: Vec<serde_json::Value>) -> State {
    let mut s = state();
    let page = &mut s.features.worlds.discover;
    page.tab = Some(tab);
    page.ready = true;
    let results = page.results_mut(tab);
    results.query = Some("pug".to_owned());
    results.load = Load::Ready;
    results.rows = rows;
    s
}

#[test]
fn every_search_tab_shows_its_results() {
    for tab in Tab::ALL {
        let row = json!({ "id": "x_1", "name": "Pug", "displayName": "Pug", "memberCount": 3 });
        let runtime = frame(searching(tab, vec![row]), Route::Search, SIZE);
        assert!(runtime.find("result-x_1").is_some(), "{tab:?}");
    }
}

#[test]
fn every_avatar_result_is_in_the_list() {
    let rows = (0..15).map(|n| json!({ "id": format!("avtr_{n}"), "name": "A" })).collect();
    let runtime = frame(searching(Tab::Avatar, rows), Route::Search, SIZE);
    assert!(runtime.find("result-avtr_14").is_some());
    assert!(runtime.state.backend.calls().is_empty());
}

#[test]
fn the_end_of_the_results_asks_for_more_and_adds_them() {
    let mut s = searching(Tab::User, Vec::new());
    let people = |from: usize, count: usize| (from..from + count).map(|n| json!({ "id": format!("usr_{n}") })).collect();
    super::discover::host::land_results(&mut s, Tab::User, 0, Ok(people(0, 50)));
    assert_eq!(s.features.worlds.discover.users.next, Some(50));
    super::discover::host::more(&mut s, Tab::User);
    assert!(s.backend.calls().contains(&"app__vrchat_users_search"));
    let users = &s.features.worlds.discover.users;
    assert_eq!((users.adding, &users.request["params"]["offset"]), (true, &json!(50)));
    super::discover::host::land_results(&mut s, Tab::User, 0, Ok(people(50, 7)));
    let users = &s.features.worlds.discover.users;
    assert_eq!((users.rows.len(), users.next), (57, None));
}

#[test]
fn clearing_drops_results_and_late_answers() {
    let row = json!({ "id": "wrld_1", "name": "Pug" });
    let mut runtime = frame(searching(Tab::World, vec![row.clone()]), Route::Search, SIZE);
    let seq = runtime.state.features.worlds.discover.worlds.seq;
    press(&mut runtime, "discover-clear");
    let mut s = State::default();
    s.features.worlds = runtime.state.features.worlds.clone();
    super::discover::host::land_results(&mut s, Tab::World, seq, Ok(vec![row]));
    assert!(s.features.worlds.discover.worlds.rows.is_empty());
}



#[test]
fn hot_worlds_show_a_hero_and_cards() {
    let mut s = state();
    let world = |id: &str| HotWorld {
        id: id.to_owned(),
        name: id.to_owned(),
        users: 5,
        instances: 1,
        ..HotWorld::default()
    };
    let feed = &mut s.features.worlds.discover.hot.feeds[0];
    feed.load = Load::Ready;
    feed.worlds = vec![world("wrld_a"), world("wrld_b"), world("wrld_c")];
    let mut runtime = frame(s, Route::Search, SIZE);
    for id in ["wrld_a", "wrld_b", "wrld_c"] {
        assert!(runtime.find(&format!("hot-{id}")).is_some(), "{id}");
    }
    press(&mut runtime, "hot-mode-discover");
    assert!(runtime.state.features.worlds.discover.hot.discover);
    assert!(runtime.state.backend.calls().contains(&"app__vrchat_instances_discover_get"));
}

#[test]
fn an_unconfigured_avatar_search_offers_setup() {
    let mut s = state();
    s.features.worlds.discover.tab = Some(Tab::Avatar);
    s.features.worlds.discover.ready = true;
    let mut runtime = frame(s, Route::Search, SIZE);
    press(&mut runtime, "discover-set-up");
    assert!(runtime.find("provider-0").is_some());
}

#[test]
fn choosing_a_tab_searches_for_what_is_typed() {
    let mut s = searching(Tab::User, Vec::new());
    s.features.worlds.discover.text = TextEdit::new("pug");
    let mut runtime = frame(s, Route::Search, SIZE);
    press(&mut runtime, "discover-tab-group");
    assert_eq!(runtime.state.features.worlds.discover.tab, Some(Tab::Group));
    assert!(runtime.state.backend.calls().contains(&"app__vrchat_groups_search"));
}

#[test]
fn the_day_chart_draws_a_bar_that_opens_its_visit() {
    let mut s = visited();
    s.store.session = Some(Session { user_id: "usr_me".into(), ..Session::default() });
    let left = super::util::ms("2026-03-05T10:00:00Z");
    let date = super::util::day_of(left).expect("a date");
    let page = &mut s.features.worlds.visited;
    page.day_mode = true;
    page.day.load = Load::Ready;
    page.day.days_load = Load::Ready;
    page.day.selected = Some(date);
    page.day.days = vec![date];
    page.day.rows = vec![Activity {
        user_id: "usr_me".into(),
        location: "wrld_a:1".into(),
        left_ms: left,
        time: 600_000,
    }];
    let mut runtime = frame(s, Route::InstanceHistory, (900.0, 560.0));
    let (_, row) = runtime.find("activity-0").expect("the row");
    let (_, bar) = runtime.find("activity-bar-0").expect("its bar");
    assert!((bar - row).abs() < 9.0, "the bar is in its row: {bar} and {row}");
    press(&mut runtime, "activity-0");
    assert!(runtime.state.features.worlds.visited.details.is_some());
}

#[test]
fn details_draw_the_players_and_the_timeline() {
    let mut s = visited();
    let visit = s.features.worlds.visited.rows[0].clone();
    let joined = visit.joined_ms();
    s.features.worlds.visited.details = Some(Details {
        visit,
        load: Load::Ready,
        players: vec![Player {
            user_id: "usr_a".into(),
            name: "Mika".into(),
            visits: 1,
            joined_ms: joined,
            left_ms: joined + 60_000,
            time: 60_000,
        }],
        stays: vec![Stay {
            user_id: "usr_a".into(),
            name: "Mika".into(),
            from_ms: joined,
            to_ms: joined + 60_000,
        }],
        ..Details::default()
    });
    let mut runtime = frame(s.clone(), Route::InstanceHistory, SIZE);
    assert!(runtime.find("usr_a-0").is_some(), "the player's row");
    if let Some(details) = s.features.worlds.visited.details.as_mut() {
        details.timeline = true;
    }
    runtime = frame(s, Route::InstanceHistory, SIZE);
    assert!(runtime.find("lane-0").is_some());
    let (_, lane) = runtime.find("lane-0").expect("a lane");
    let (_, bar) = runtime.find("stay-0-0").expect("its bar");
    assert!((bar - lane).abs() < 9.0, "the bar is on its own lane: {bar} and {lane}");
}

/// Hands `typed` to Discover as the command panel does, then opens it.
fn handed_over(typed: &str, ready: bool) -> Box<Runtime<State>> {
    let mut s = state();
    s.features.worlds.discover.ready = ready;
    s.search_query = TextEdit::new(typed.to_owned());
    let mut runtime = Box::new(frame(s, Route::Search, SIZE));
    runtime.update(super::discover::host::open);
    runtime
}

#[test]
fn text_from_the_command_panel_is_searched_in_worlds() {
    let runtime = handed_over("  rooftop ", true);
    let s = &runtime.state;
    let page = &s.features.worlds.discover;
    assert_eq!((page.tab, page.text.text.as_str()), (Some(Tab::World), "rooftop"));
    assert_eq!(page.worlds.query.as_deref(), Some("rooftop"));
    assert!(s.search_query.text.is_empty(), "taken, so it is not searched again");
    assert!(s.backend.calls().contains(&"app__vrchat_worlds_search"));
}

#[test]
fn a_handed_over_search_waits_for_the_stored_settings() {
    let runtime = handed_over("rooftop", false);
    assert!(runtime.state.features.worlds.discover.search_when_ready);
    assert!(!runtime.state.backend.calls().contains(&"app__vrchat_worlds_search"));
}

#[test]
fn blank_handed_over_text_leaves_discover_alone() {
    let runtime = handed_over("   ", true);
    assert_eq!(runtime.state.features.worlds.discover.tab, None);
}
