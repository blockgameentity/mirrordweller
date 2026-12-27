use rune::{Env, Runtime};
use serde_json::{Value, json};

use super::model::{self, Sizes};
use super::*;

const STORED: &str = r#"{"dashboards":[
  {"id":"a","name":" Home ","icon":"","rows":[
    {"panels":["feed",{"key":"widget:feed"}],"direction":"vertical"},
    {"id":"r","panels":[]},
    {"id":"s","panels":[null,"",{"key":""}]}]},
  {"name":"no id","rows":[]}]}"#;

#[test]
fn stored_dashboards_read_and_write_in_reacts_shape() {
    let boards = model::parse(STORED);
    assert_eq!(boards.len(), 1);
    assert_eq!((boards[0].name.as_str(), boards[0].icon.as_str()), ("Home", "lucide:LayoutDashboard"));
    assert_eq!(boards[0].rows.len(), 2);
    assert_eq!(boards[0].rows[0].panels[1], json!({ "key": "widget:feed", "config": {} }));
    assert_eq!(boards[0].rows[1].panels, [Value::Null, Value::Null]);
    let written = model::to_json(&boards);
    assert_eq!(model::parse(&written), boards);
    let value: Value = serde_json::from_str(&written).expect("json");
    assert_eq!(value["dashboards"][0]["rows"][0]["direction"], "vertical");
    assert!(value["dashboards"][0]["rows"][0].get("id").is_none(), "loading adds no ids");
    assert!(model::parse("junk").is_empty());
}

#[test]
fn names_and_row_edits_follow_react() {
    let mut boards = model::parse(STORED);
    assert_eq!(model::next_name(&boards, "Home"), "Home 1");
    let board = &mut boards[0];
    board.add_row(9, 2, false);
    assert_eq!(board.rows.len(), 3);
    board.remove_panel(2, 0);
    board.remove_panel(2, 0);
    assert_eq!(board.rows.len(), 2, "a row goes with its last panel");
    board.fill_ids();
    assert!(board.rows.iter().all(|row| row.id.is_some()));
}

#[test]
fn dragging_a_line_keeps_the_neighbours_above_the_minimum() {
    let mut sizes = Sizes::default();
    sizes.drag_row(2, 0, 99.0);
    assert_eq!(sizes.row_shares(2), [90.0, 10.0]);
    assert_eq!(sizes.row_shares(3).len(), 3);
    let mut all = std::collections::BTreeMap::new();
    all.insert("a".to_owned(), sizes.clone());
    assert_eq!(model::parse_sizes(&model::sizes_json(&all))["a"], sizes);
}

#[test]
fn panels_with_the_same_settings_share_a_read() {
    let feed = |config: Value| data::query_of(&json!({ "key": "widget:feed", "config": config }));
    assert_eq!(feed(json!({})), feed(json!({ "filters": ["nope"], "showType": true })));
    assert_ne!(feed(json!({})), feed(json!({ "filters": ["GPS"] })));
    assert_eq!(data::query_of(&json!("feed")), None);
}

#[test]
fn game_log_rows_say_what_they_hold() {
    let line = data::Line::from_value(&json!({ "type": "External", "message": "hi" }));
    assert_eq!(line.text, "hi");
    assert_eq!(instance::elapsed(3_900_000), "1h 5m");
}

fn shown(width: f32) -> Runtime<State> {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    s.route = Route::Dashboard;
    let mut rt = Runtime::new(s, crate::view, (width, 900.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(0.0);
}

fn wrote_config(rt: &Runtime<State>) -> bool {
    rt.state.backend.calls().contains(&"app__config_set_values")
}

#[test]
fn a_new_dashboard_is_built_saved_and_deleted() {
    let mut rt = shown(1400.0);
    press(&mut rt, "dashboard-new");
    assert_eq!(rt.state.features.dashboard.boards.len(), 3);
    assert!(rt.state.features.dashboard.draft.is_some(), "a new one opens in edit mode");
    press(&mut rt, "dashboard-add-first");
    assert_eq!(rt.state.features.dashboard.picker, Some((0, 0)));
    press(&mut rt, "dashboard-option-widget:game-log");
    press(&mut rt, "dashboard-save");
    let slice = &rt.state.features.dashboard;
    assert!(slice.draft.is_none());
    let board = &slice.boards[2];
    assert_eq!(board.rows[0].panels[0], json!({ "key": "widget:game-log", "config": { "filters": [] } }));
    assert!(wrote_config(&rt));

    press(&mut rt, "dashboard-edit");
    press(&mut rt, "dashboard-left");
    assert_eq!(rt.state.features.dashboard.boards[1].id, rt.state.features.dashboard.current);
    press(&mut rt, "dashboard-delete");
    assert!(rt.state.ui.confirm.is_some());
}

#[test]
fn a_widget_setting_is_stored_at_once() {
    let mut rt = shown(1400.0);
    press(&mut rt, "widget-0-0-configure");
    press(&mut rt, "widget-0-0-set-GPS");
    let panel = &rt.state.features.dashboard.boards[0].rows[0].panels[0];
    assert_eq!(panel["config"]["filters"], json!(["Online", "Offline", "Status", "Avatar", "Bio"]));
    assert!(wrote_config(&rt));
    press(&mut rt, "dashboard-tab-demo-pages");
    assert_eq!(rt.state.features.dashboard.current, "demo-pages");
    assert!(rt.find("dashboard-panel-0-0").is_some(), "an embedded page draws");
    assert!(crate::features::route_on_screen(&rt.state, Route::Feed), "and stays live");
}

#[test]
fn editing_is_cancelled_without_a_trace() {
    let mut rt = shown(700.0);
    let before = rt.state.features.dashboard.boards.clone();
    press(&mut rt, "dashboard-edit");
    press(&mut rt, "dashboard-remove-row-0");
    press(&mut rt, "dashboard-cancel");
    assert_eq!(rt.state.features.dashboard.boards, before);
    assert!(rt.state.features.dashboard.draft.is_none());
}

#[test]
fn a_place_offers_its_menu_on_the_secondary_button() {
    let mut rt = shown(1400.0);
    let (x, y) = (0..12)
        .find_map(|at| rt.find(&format!("widget-0-0-{at}-place")))
        .expect("a place in the feed widget");
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.0);
    rt.frame(0.0);
    assert!(rt.state.features.dashboard.place.is_some());
    assert!(rt.state.ui.is_open("dashboard-place"));
}

#[test]
fn arrow_keys_move_a_focused_line() {
    let mut rt = shown(1400.0);
    press(&mut rt, "dashboard-row-line-0");
    let before = rt.state.features.dashboard.sizes.get(&rt.state.features.dashboard.current).cloned().unwrap_or_default();
    let key = rune::KeyEvent { key: rune::Key::Down, mods: rune::Mods::default() };
    rt.key(key);
    rt.frame(0.0);
    let id = rt.state.features.dashboard.current.clone();
    let after = rt.state.features.dashboard.sizes[&id].row_shares(2);
    assert!(after[0] > before.row_shares(2)[0], "down moves the line down: {after:?}");
    assert!(wrote_config(&rt));
}

#[test]
fn a_split_row_stands_one_over_the_other_where_it_is_narrow() {
    let top = |rt: &Runtime<State>, key: &str| rt.find(key).unwrap_or_else(|| panic!("no {key}")).1;
    let rt = shown(1600.0);
    assert!((top(&rt, "dashboard-panel-0-0") - top(&rt, "dashboard-panel-0-1")).abs() < 1.0);
    let half = panel_width(&rt.state, (0, 0));
    assert!(half < crate::shell::page_width(&rt.state) / 2.0, "{half}");
    let rt = shown(420.0);
    assert!(top(&rt, "dashboard-panel-0-1") > top(&rt, "dashboard-panel-0-0") + 100.0);
    assert!(panel_width(&rt.state, (0, 0)) > 380.0, "each has the whole width");
}

#[test]
fn a_page_in_a_panel_is_told_the_panels_width() {
    let rt = shown(1600.0);
    let whole = crate::shell::page_width(&rt.state);
    let told = crate::ui::measure::inside(Some(500.0), || {
        (crate::shell::page_width(&rt.state), crate::ui::phone())
    });
    assert_eq!(told, (500.0, true));
    assert_eq!((crate::shell::page_width(&rt.state), crate::ui::phone()), (whole, false));
}

#[test]
fn every_panel_has_a_name_and_an_only_dashboard_no_arrows() {
    for panel in crate::dashboard::WIDGETS.iter().chain(crate::dashboard::selectable_pages()) {
        assert!(!names::name(panel).is_empty() && names::about(panel).is_some(), "{}", panel.key);
        assert!(names::route(panel).is_some(), "{}", panel.key);
    }
    let mut rt = shown(1400.0);
    rt.state.features.dashboard.boards.truncate(1);
    press(&mut rt, "dashboard-edit");
    assert!(rt.find("dashboard-left").is_none());
}
