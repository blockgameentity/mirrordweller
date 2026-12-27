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

mod going_back;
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

fn window_sized(width: f32, height: f32, route: Route) -> Runtime<State> {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    crate::features::selfprofile::demo(&mut s);
    s.store.connection.game_running = false;
    s.route = route;
    s.side_panel_open = true;
    slice::edit(&mut s, |sh| {
        sh.config_loaded = true;
    });
    let mut window = Runtime::new(s, crate::view, (width, height), Env::new(true, 1.0));
    window.frame(0.0);
    window.frame(1.0);
    window.frame(2.0);
    window
}

#[test]
fn phone_layout_uses_bottom_nav_full_width_pages_and_exclusive_dock() {
    let mut window = window_sized(390.0, 844.0, Route::Feed);
    assert!(super::is_phone(&window.state));
    assert!(!super::is_portrait(&window.state));
    assert!(!super::is_ultrawide(&window.state));
    assert_eq!(super::nav::width(&window.state), 0.0);
    assert_eq!(super::page_width(&window.state), 390.0);
    let (nav_rect, _) = window.presented("sidebar").expect("bottom nav bar should appear on phone");
    assert!(nav_rect[1] > 700.0 && nav_rect[2] >= 380.0, "nav should span the bottom on phone: {nav_rect:?}");
    assert!(window.find("self-header").is_none(), "friends dock should stay closed by default on phone");

    // Toggling the dock opens it full-width over the page.
    press(&mut window, "toggle-dock");
    assert!(window.find("self-header").is_some(), "friends dock should open when toggled on phone");

    // What the bar has no room for is in its menu. Going there closes the dock.
    assert!(window.find("status-bar").is_none(), "a phone has no status bar while all is well");
    window.update(|s: &mut State, _tx| s.store.connection.indicator = "minor".to_owned());
    window.frame(3.2);
    assert!(window.find("status-servers").is_some(), "but it says when VRChat is in trouble");
    assert!(window.find("status-vrchat").is_none() && window.find("status-right").is_none());
    window.update(|s: &mut State, _tx| s.store.connection.indicator.clear());
    window.frame(3.3);
    press(&mut window, "nav-more-button");
    window.frame(3.5);
    press(&mut window, "nav-settings");
    assert_eq!(window.state.route, Route::Settings);
    assert!(window.find("self-header").is_none(), "navigating on phone should close the dock");

    // Entity details on phone open full-page but stay compact (not wide desktop layout).
    let id = window.state.store.roster.friends.keys().next().cloned().expect("a friend");
    window.update(|s: &mut State, tx| super::inspect(s, Kind::User, &id, "Miru", tx));
    window.frame(4.0);
    window.frame(5.0);
    assert!(super::full_page(&window.state));
    assert!(!super::detail_is_wide(&window.state));
}

#[test]
fn portrait_layout_auto_slims_nav_and_gives_now_full_width() {
    let mut window = window_sized(1080.0, 1920.0, Route::Feed);
    assert!(super::is_portrait(&window.state));
    assert!(!super::is_phone(&window.state));
    assert!(!super::is_ultrawide(&window.state));
    assert_eq!(super::nav::width(&window.state), 52.0);
    assert_eq!(super::dock::width(&window.state), 284.0);

    // Users on a portrait monitor can still expand and re-collapse the left rail.
    press(&mut window, "nav-collapse");
    assert_eq!(super::nav::width(&window.state), 184.0);
    press(&mut window, "nav-collapse");
    assert_eq!(super::nav::width(&window.state), 52.0);

    // On Now, latest activity is not duplicated beside or below places.
    window.update(|s: &mut State, tx| super::go(s, Route::FriendLocations, tx));
    window.frame(4.0);
    window.frame(5.0);
    let (places_rect, _) = window.presented("now-places").expect("places list");
    assert!(window.presented("latest-scroll").is_none(), "latest activity must not duplicate timeline");
    assert!(
        (places_rect[2] - super::page_width(&window.state)).abs() < 2.0,
        "places should span the full page width"
    );
}

#[test]
fn favorite_friends_hides_friends_dock_by_default() {
    let mut window = window();
    assert!(super::panel::visible(&window.state));
    window.update(|s: &mut State, tx| super::go(s, Route::FavoriteFriends, tx));
    window.frame(4.0);
    window.frame(5.0);
    assert!(
        !super::panel::visible(&window.state),
        "FavoriteFriends already lists friends, so the right Friends dock hides by default"
    );
}

#[test]
fn left_nav_group_cards_hide_when_groups_are_already_shown() {
    let mut window = window();
    window.update(|s: &mut State, _| {
        config::set(s, "sidebarShowGroupInstances", "true");
        super::dock::groups_data::demo(s);
    });
    window.frame(4.0);
    assert!(window.find("nav-groups").is_some(), "group cards show on Feed when dock is on Friends");

    // Switching the visible right dock to Groups hides the duplicate left-nav group cards.
    window.update(|s: &mut State, _| {
        s.side_panel_tab = crate::sidepanel::SystemTab::Groups.key().to_owned();
    });
    window.frame(5.0);
    assert!(window.find("nav-groups").is_none(), "group cards hide when dock shows Groups");

    // Switching dock back to Friends restores group cards on Feed, but MyGroups hides them.
    window.update(|s: &mut State, tx| {
        s.side_panel_tab = crate::sidepanel::SystemTab::Friends.key().to_owned();
        super::go(s, Route::MyGroups, tx);
    });
    window.frame(6.0);
    assert!(window.find("nav-groups").is_none(), "group cards hide on MyGroups");

    // On Now -> Groups, group cards also hide.
    window.update(|s: &mut State, tx| {
        super::go(s, Route::FriendLocations, tx);
        s.features.now.prefs.worlds_view = false;
        s.features.now.places.segment = crate::features::now::places::model::Segment::Groups;
    });
    window.frame(7.0);
    assert!(window.find("nav-groups").is_none(), "group cards hide on Now -> Groups");
}

#[test]
fn left_nav_omits_primary_section_pins_below_divider() {
    let mut window = window();
    window.update(|s: &mut State, _| {
        let layout = json!({
            "version": 1,
            "layout": [
                { "type": "item", "key": "feed" },
                { "type": "item", "key": "friends-locations" },
                { "type": "item", "key": "player-list" },
                { "type": "item", "key": "tool-screenshot-metadata" }
            ]
        });
        config::set(s, crate::nav::NAV_CONFIG_KEY, layout.to_string());
    });
    window.frame(4.0);
    assert!(window.find("pin-feed").is_none(), "primary section pin feed should not duplicate nav");
    assert!(
        window.find("pin-friends-locations").is_none(),
        "primary section pin friends-locations should not duplicate nav"
    );
    assert!(
        window.find("pin-player-list").is_some(),
        "secondary-tab pin player-list remains available"
    );
    assert!(
        window.find("pin-tool-screenshot-metadata").is_some(),
        "explicit tool-* pin remains available"
    );
}

#[test]
fn ultrawide_layout_widens_chrome_and_keeps_detail_beside_friends_dock() {
    let mut window = window_sized(3440.0, 1440.0, Route::Feed);
    assert!(super::is_ultrawide(&window.state));
    assert!(!super::is_phone(&window.state));
    assert!(!super::is_portrait(&window.state));
    assert_eq!(super::nav::width(&window.state), 204.0);
    assert_eq!(super::dock::width(&window.state), 352.0);

    let id = window.state.store.roster.friends.keys().next().cloned().expect("a friend");
    window.update(|s: &mut State, tx| super::inspect(s, Kind::User, &id, "Miru", tx));
    window.frame(4.0);
    window.frame(5.0);
    assert_eq!(super::dock::width(&window.state), 852.0, "352px friends + 500px detail side-by-side");
    assert!(!super::full_page(&window.state));
    assert!(!super::detail_is_wide(&window.state));
}

