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
    press(&mut window, "status-zoom");
    assert!(window.state.ui.is_open("shell-zoom"));
    assert_eq!(focused(&mut window).as_deref(), Some("zoom-out"));
    key(&mut window, Key::Escape, Mods::default());
    assert!(!window.state.ui.is_open("shell-zoom"));
    assert!(window.state.dialog.is_open(), "one thing at a time");
    key(&mut window, Key::Escape, Mods::default());
    assert!(!window.state.dialog.is_open());
}

#[test]
fn escape_closes_the_assistant_and_tab_stays_inside_it() {
    let mut window = window();
    window.update(|s: &mut State, _| s.assistant.open = true);
    window.frame(2.0);
    window.frame(3.0);
    for _ in 0..12 {
        key(&mut window, Key::Tab, Mods::default());
        let at = focused(&mut window).unwrap_or_default();
        assert!(!at.starts_with("section-") && !at.starts_with("tab-"), "Tab left for {at}");
    }
    key(&mut window, Key::Escape, Mods::default());
    assert!(!window.state.assistant.open);
}
