//! The window driven by the keyboard alone, and after clicks.

use rune::{Key, KeyEvent, Mods, Runtime};

use super::{press, window as made};
use crate::entitydialog::Kind;
use crate::state::{Route, State};

fn window() -> Runtime<State> {
    let mut window = made();
    // What the app registers in `main`.
    window.on_key = Some(crate::shell::window_key);
    window
}

fn key(window: &mut Runtime<State>, key: Key, mods: Mods) {
    window.key(KeyEvent { key, mods });
    window.frame(4.0);
    window.frame(5.0);
}

fn ctrl(window: &mut Runtime<State>, chord: char) {
    let mods = Mods { ctrl: true, cmd: true, ..Mods::default() };
    key(window, Key::Command(chord), mods);
}

fn focused(window: &mut Runtime<State>) -> Option<String> {
    window.elements().iter().find(|e| e.focused).and_then(|e| e.key.clone())
}

/// Presses Tab until the control keyed `wanted` has the focus.
fn tab_to(window: &mut Runtime<State>, wanted: &str) {
    for _ in 0..80 {
        key(window, Key::Tab, Mods::default());
        if focused(window).as_deref() == Some(wanted) {
            return;
        }
    }
    panic!("Tab never reached {wanted}");
}

#[test]
fn shortcuts_work_after_any_press() {
    for target in ["section-people", "status-bar", "page-title"] {
        let mut window = window();
        press(&mut window, target);
        ctrl(&mut window, '/');
        assert!(window.state.shortcuts_open, "after a press on {target}");
    }
}

#[test]
fn tab_reaches_the_sections_and_enter_and_space_press_them() {
    let mut window = window();
    tab_to(&mut window, "section-people");
    let shown = window.elements().iter().any(|e| e.focused && e.focus_visible);
    assert!(shown, "the keyboard shows where it is");
    key(&mut window, Key::Enter, Mods::default());
    assert_eq!(crate::section::Section::of(window.state.route).map(|s| s.key()), Some("section-people"));
    tab_to(&mut window, "section-timeline");
    key(&mut window, Key::Text(" ".into()), Mods::default());
    assert_eq!(crate::section::Section::of(window.state.route).map(|s| s.key()), Some("section-timeline"));
}

#[test]
fn a_press_shows_no_focus_ring() {
    let mut window = window();
    press(&mut window, "section-people");
    assert!(!window.elements().iter().any(|e| e.focus_visible));
}

#[test]
fn arrows_move_between_page_tabs() {
    let mut window = window();
    let tabs = crate::section::Section::of(Route::Feed).expect("a section").tabs();
    press(&mut window, &format!("tab-{}", tabs[0].route.slug().as_key()));
    key(&mut window, Key::Right, Mods::default());
    assert_eq!(window.state.route, tabs[1].route);
}

#[test]
fn escape_closes_the_dock_panel_but_a_popover_first() {
    let mut window = window();
    window.update(|s: &mut State, tx| crate::shell::inspect(s, Kind::User, "usr_x", "Someone", tx));
    window.frame(2.0);
    window.frame(3.0);
    press(&mut window, "status-servers");
    assert!(window.state.ui.is_open("shell-servers"));
    assert_eq!(focused(&mut window).as_deref(), Some("status-page"));
    key(&mut window, Key::Escape, Mods::default());
    assert!(!window.state.ui.is_open("shell-servers"));
    assert!(window.state.dialog.is_open(), "one thing at a time");
    key(&mut window, Key::Escape, Mods::default());
    assert!(!window.state.dialog.is_open());
}

#[test]
fn ctrl_plus_minus_and_0_scale_the_whole_window() {
    let mut window = window();
    let wide = crate::shell::page_width(&window.state);
    for _ in 0..4 {
        ctrl(&mut window, '+');
    }
    ctrl(&mut window, '=');
    assert_eq!(window.state.ui.toasts.visible().count(), 1, "one notice, kept up to date");
    assert_eq!((window.state.zoom_level, window.zoom()), (125, 1.25));
    // Bigger things leave less room, so the pages lay out for a smaller window.
    assert!(crate::shell::page_width(&window.state) < wide);
    ctrl(&mut window, '-');
    assert_eq!(window.state.zoom_level, 120);
    ctrl(&mut window, '0');
    assert_eq!((window.state.zoom_level, window.zoom()), (100, 1.0));
    press(&mut window, "zoom-in");
    assert_eq!(window.state.zoom_level, 105);
}

#[test]
fn a_changed_setting_does_not_undo_what_the_window_was_given() {
    let mut window = window();
    ctrl(&mut window, '+');
    window.state.nav_collapsed = true;
    crate::shell::config::persist_window(&mut window.state);
    let level = window.state.zoom_level;
    assert_ne!(level, 100);
    // Every change in Settings puts its whole copy on the window.
    crate::features::settings::save(&mut window.state, "stripedDataTableMode", "true");
    assert_eq!(window.state.zoom_level, level);
    assert!(window.state.nav_collapsed);
}

#[test]
fn a_zoom_before_the_stored_one_is_read_stays() {
    let mut window = window();
    crate::shell::slice::edit(&mut window.state, |sh| sh.config_loaded = false);
    ctrl(&mut window, '+');
    assert_eq!(window.state.zoom_early, Some(105));
}
