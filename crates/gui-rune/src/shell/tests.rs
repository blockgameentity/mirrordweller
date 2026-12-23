//! The shell driven as a person would: presses, keys and the wheel on a window
//! of made-up people.

use rune::{Env, Mods, Runtime, WheelEvent};
use serde_json::json;

use super::{config, slice};
use crate::entitydialog::Kind;
use crate::state::{Route, State};

const ROOM: &str = "wrld_00000000-0000-4000-8000-000000000001:12345~group(grp_00000000-0000-4000-8000-000000000002)~groupAccessType(plus)";

fn window() -> Runtime<State> {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    crate::features::selfprofile::demo(&mut s);
    if let Some(session) = s.store.session.as_mut() {
        session.user["location"] = json!(ROOM);
        session.user["accountStanding"] = json!("restricted");
    }
    s.store.connection.game_running = false;
    s.route = Route::Feed;
    s.side_panel_open = true;
    slice::edit(&mut s, |sh| {
        sh.config_loaded = true;
        sh.group_names
            .insert("grp_00000000-0000-4000-8000-000000000002".to_owned(), "Night Owls".to_owned());
    });
    let mut window = Runtime::new(s, crate::view, (1280.0, 800.0), Env::new(true, 1.0));
    window.frame(0.0);
    window.frame(1.0);
    window
}

fn press(window: &mut Runtime<State>, key: &str) {
    let (x, y) = window.find(key).unwrap_or_else(|| panic!("{key} is not on screen"));
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    window.frame(2.0);
    window.frame(3.0);
}

fn saved(window: &Runtime<State>) -> usize {
    let calls = window.state.backend.calls();
    calls.iter().filter(|call| **call == "app__vrchat_current_user_update").count()
}

#[test]
fn the_status_text_saves_when_the_pointer_goes_elsewhere() {
    let mut window = window();
    press(&mut window, "self-status");
    assert!(slice::read(&window.state, |sh| sh.editing_status));
    window.ime(rune::Ime::Commit("!".to_owned()));
    window.frame(4.0);
    window.frame(5.0);
    assert!(slice::read(&window.state, |sh| sh.editing_status), "typing must not close the field");
    assert_eq!(saved(&window), 0);
    press(&mut window, "status-bar");
    assert!(!slice::read(&window.state, |sh| sh.editing_status));
    assert_eq!(saved(&window), 1);
}

#[test]
fn the_location_line_opens_the_world_and_the_group() {
    let mut window = window();
    press(&mut window, "self-world");
    assert_eq!(window.state.dialog.active.as_ref().map(|it| it.kind), Some(Kind::World));
    window.update(|s: &mut State, _| super::close_detail(s));
    window.update(|s: &mut State, _| s.dialog = Default::default());
    window.frame(4.0);
    press(&mut window, "self-group");
    assert_eq!(window.state.dialog.active.as_ref().map(|it| it.kind), Some(Kind::Group));
}

#[test]
fn a_restricted_account_is_marked_and_its_entry_opens_the_editor() {
    let mut window = window();
    assert!(window.find("self-standing").is_some());
    press(&mut window, "self-name");
    press(&mut window, "self-account-entry");
    assert!(window.state.ui.is_open("selfprofile"), "{:?}", window.state.ui.open);
}

#[test]
fn a_pinned_tool_appears_in_the_navigation_and_leaves_it() {
    let tool = crate::toolscatalog::TOOLS
        .iter()
        .find(|tool| super::nav::layout::pinned_tool(&format!("tool-{}", tool.key)).is_some())
        .expect("a tool that can be pinned");
    let mut window = window();
    let shown = |window: &Runtime<State>| {
        let (layout, _) = super::nav::current(&window.state);
        layout.keys().contains(&format!("tool-{}", tool.key))
    };
    let before = shown(&window);
    window.update(|s: &mut State, _| super::unpin_tool(s, tool.key));
    window.update(|s: &mut State, _| super::pin_tool(s, tool.key));
    window.frame(4.0);
    assert!(super::is_tool_pinned(&window.state, tool.key), "was {before}");
    assert!(shown(&window));
    assert!(window.find(&format!("pin-tool-{}", tool.key)).is_some(), "not drawn");
    window.update(|s: &mut State, _| super::unpin_tool(s, tool.key));
    window.frame(5.0);
    assert!(!super::is_tool_pinned(&window.state, tool.key));
    assert!(window.find(&format!("pin-tool-{}", tool.key)).is_none());
}

#[test]
fn ctrl_and_the_wheel_over_the_friends_list_zooms_instead_of_scrolling() {
    let mut window = window();
    window.update(|s: &mut State, _| config::set(s, "ctrlWheelZoom", "true"));
    window.frame(4.0);
    let (x, y) = window.find("status-bar").expect("status bar");
    // Somewhere inside the dock's list, which scrolls.
    let (x, y) = (window.find("self-header").map_or(x, |it| it.0), y / 2.0);
    let zoom = window.state.zoom_level;
    window.wheel_event(WheelEvent::new(0.0, 120.0).at(x, y).mods(Mods { cmd: true, ..Mods::default() }));
    window.frame(5.0);
    assert!(window.state.zoom_level > zoom, "zoom stayed at {zoom}");
}

#[test]
fn a_system_mode_follows_the_scheme_at_start_and_as_it_changes() {
    let mut window = window();
    window.update(|s: &mut State, _| crate::features::themes::chose_mode(s, "system"));
    window.frame(4.0);
    window.frame(5.0);
    assert!(window.state.dark, "the window was made with a dark system");
    for (at, dark) in [(6.0, false), (8.0, true), (10.0, false)] {
        window.set_system_dark(dark);
        window.frame(at);
        window.frame(at + 1.0);
        assert_eq!(window.state.dark, dark);
    }
    window.update(|s: &mut State, _| crate::features::themes::chose_mode(s, "dark"));
    window.update(|s: &mut State, _| s.dark = true);
    window.frame(12.0);
    window.frame(13.0);
    assert!(window.state.dark, "a chosen mode is left alone");
}

#[test]
fn a_feature_dialog_holds_the_hidden_window_open_and_no_page_does_by_itself() {
    let mut window = window();
    let mut at = 4.0;
    let pages = crate::section::Section::ALL
        .iter()
        .flat_map(|section| section.tabs().iter().map(|tab| tab.route))
        .chain([Route::Settings, Route::Themes, Route::Notification]);
    for route in pages {
        window.update(|s: &mut State, tx| super::go(s, route, tx));
        window.frame(at);
        window.frame(at + 1.0);
        at += 2.0;
        // The tools page keeps a watcher on the layer, which is no dialog; the
        // sidebar window below, the only one that hides, builds no page.
        assert!(route == Route::Tools || !crate::ui::open::layer_open(), "{route:?} draws over itself");
        window.update(|s: &mut State, _| s.window_sidebar_mode = true);
        window.frame(at);
        window.frame(at + 1.0);
        assert!(!crate::ui::open::layer_open(), "{route:?} holds the sidebar window");
        window.update(|s: &mut State, _| s.window_sidebar_mode = false);
    }
    window.update(|s: &mut State, _| crate::features::selfprofile::demo_dialog(s, "status"));
    window.frame(at);
    window.frame(at + 1.0);
    assert!(crate::ui::open::layer_open());
}

mod keyboard;

#[test]
fn opening_a_person_puts_their_hover_card_away() {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    super::dock::demo_hover(&mut s, "Juno");
    let hover = |s: &State| slice::read(s, |sh| sh.hover.is_some());
    assert!(hover(&s));
    let id = s.store.roster.friends.keys().next().cloned().unwrap_or_default();
    super::inspect(&mut s, Kind::User, &id, "Juno", &mut rune::Tx::default());
    assert!(!hover(&s));
}
