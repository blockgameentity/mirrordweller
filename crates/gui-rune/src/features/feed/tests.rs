//! The page drawn at its smallest size with rows in it.

use rune::{Cx, El, Env, Runtime};

use super::kind::Kind;
use super::prefs::View;
use super::row::Row;
use super::view;
use crate::state::{Route, State};
use crate::store::Load;

fn draw(s: &State, _: &mut Cx<State>) -> El {
    let k = rune_kit::Kit::neutral(true);
    let mut layer = Vec::new();
    let page = view::page(s, &k, &mut layer, Route::Feed).unwrap_or_else(rune::el);
    let actions = view::header_actions(s, &k, &mut layer, Route::Feed);
    view::overlays(s, &k, &mut layer);
    rune::col()
        .w_full()
        .h_full()
        .child(rune::row().children(actions))
        .child(page)
        .children(layer)
}

fn frame(state: State) -> Runtime<State> {
    let mut runtime = Runtime::new(state, draw, (880.0, 560.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime
}

fn press(runtime: &mut Runtime<State>, key: &str) {
    let (x, y) = runtime.find(key).unwrap_or_else(|| panic!("{key} is not on screen"));
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.frame(0.1);
}

fn entry(kind: Kind, id: i64, name: &str) -> Row {
    Row {
        kind: Some(kind),
        row_id: Some(id),
        source_rank: Some(1),
        created_at: "2026-03-01T10:00:00.000Z".into(),
        at_ms: crate::iso::parse_millis("2026-03-01T10:00:00.000Z").unwrap_or(0) - id,
        user_id: format!("usr_{id}"),
        display_name: name.into(),
        ..Row::default()
    }
}

fn filled() -> State {
    let mut s = State::default();
    s.features.feed.load = Load::Ready;
    s.features.feed.prefs.welcome_seen = true;
    s.features.feed.prefs.view = View::Sentences;
    s.features.feed.main.load = Load::Ready;
    s.features.feed.main.at_top = true;
    let mut status = entry(Kind::Status, 1, "Mika");
    status.status = "busy".into();
    status.previous_status = "active".into();
    status.status_description = "afk".into();
    let mut bio = entry(Kind::Bio, 2, "Ren");
    bio.previous_bio = "cats".into();
    bio.bio = "dogs".into();
    let mut online = entry(Kind::Online, 3, "Sol");
    online.location = "wrld_a:1".into();
    online.world_name = "The Great Pug".into();
    s.features.feed.main.rows = vec![status, bio, online];
    s
}

#[test]
fn an_empty_feed_says_so() {
    let mut s = State::default();
    s.features.feed.load = Load::Ready;
    s.features.feed.main.load = Load::Ready;
    let runtime = frame(s);
    assert!(runtime.find("empty").is_some());
    assert!(runtime.find("feed-search").is_some());
}

#[test]
fn a_row_opens_to_its_details_and_shuts_again() {
    let mut runtime = frame(filled());
    let row = runtime.state.features.feed.main.rows[1].id();
    let line = format!("feed-row-{row}");
    let detail = format!("feed-detail-{row}");
    assert!(runtime.find(&detail).is_none());
    press(&mut runtime, &format!("feed-time-{row}"));
    assert!(runtime.find(&detail).is_some());
    assert!(runtime.find(&line).is_some());
    press(&mut runtime, &format!("feed-time-{row}"));
    assert!(runtime.find(&detail).is_none());
}

#[test]
fn a_type_chip_narrows_the_query() {
    let mut runtime = frame(filled());
    press(&mut runtime, "feed-chip-GPS");
    assert_eq!(runtime.state.features.feed.main.query.kinds, [Kind::Gps]);
    press(&mut runtime, "feed-chip-all");
    assert!(runtime.state.features.feed.main.query.kinds.is_empty());
}

#[test]
fn the_table_and_the_columns_draw() {
    let mut s = filled();
    s.features.feed.prefs.view = View::Table;
    let runtime = frame(s);
    assert!(runtime.find("feed-table-head").is_some());
    assert!(runtime.find("feed-table-rows").is_some());

    let mut s = filled();
    s.features.feed.prefs.view = View::Columns;
    let mut stream = s.features.feed.main.clone();
    stream.query = Default::default();
    s.features.feed.column_streams.insert("location".into(), stream);
    let runtime = frame(s);
    assert!(runtime.find("feed-column-fav").is_some());
    assert!(runtime.find("feed-column-more-location").is_some());
}

#[test]
fn the_row_menu_opens_from_its_button() {
    let mut s = filled();
    s.signed_in = true;
    s.route = Route::Feed;
    let row = s.features.feed.main.rows[2].id();
    let mut runtime = frame(s);
    press(&mut runtime, &format!("feed-more-{row}"));
    assert!(runtime.state.features.feed.menu.is_some());
}

#[test]
fn the_first_event_on_the_feed_loads_it() {
    let mut s = State { signed_in: true, route: Route::Feed, ..State::default() };
    let event = crate::backend::events::Event {
        name: "authenticatedSessionProjection".into(),
        payload: serde_json::Value::Null,
    };
    super::live::on_event(&mut s, &event, &mut rune::Tx::default());
    assert_eq!(s.features.feed.load, Load::Loading);
}

#[test]
fn turning_history_off_forgets_what_arrived_live() {
    let mut s = filled();
    let mut live = entry(Kind::Online, 9, "Ivy");
    live.row_id = None;
    s.features.feed.main.rows.push(live.clone());
    s.features.feed.column_streams.entry("a".into()).or_default().rows.push(live);
    s.features.feed.replay.push((1, super::stream::Delta::Add(Box::default())));
    super::forget_live(&mut s);
    assert!(s.features.feed.replay.is_empty());
    assert_eq!(s.features.feed.main.rows.len(), 3);
    assert!(s.features.feed.column_streams["a"].rows.is_empty());
}
