use rune::{Env, Runtime};

use super::*;
use crate::state::{Route, State};

fn shown(mut s: State, width: f32) -> Runtime<State> {
    s.route = Route::Themes;
    s.signed_in = true;
    let mut rt = Runtime::new(s, crate::view, (width, 900.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn an_enabled_theme_gives_its_colours_until_safe_mode() {
    let mut s = State { dark: false, ..State::default() };
    assert!(palette(&s).is_none());
    demo::demo_enabled(&mut s);
    let palette_now = palette(&s).expect("palette");
    assert!(palette_now.dark, "the theme decides the scheme");
    assert!(palette_now.accent.is_some() && palette_now.background.is_some());
    s.theme_safe_mode = true;
    assert!(palette(&s).is_none());
}

#[test]
fn overriding_the_accent_keeps_the_theme_but_not_its_accent() {
    let mut s = State::default();
    demo::demo_enabled(&mut s);
    s.features.themes.accent_override = true;
    derive::rebuild(&mut s.features.themes);
    let palette_now = palette(&s).expect("palette");
    assert_eq!(palette_now.accent, None);
    assert!(palette_now.background.is_some());
}

#[test]
fn a_background_picture_keeps_theme_colours_off() {
    let mut s = State::default();
    demo::demo_background(&mut s);
    assert!(palette(&s).is_none());
    let backdrop = backdrop(&s).expect("backdrop");
    assert!(backdrop.local && backdrop.scrim == 80);
}

#[test]
fn picking_an_accent_stores_it() {
    let mut s = State::default();
    demo::demo_enabled(&mut s);
    s.features.themes.community = None;
    derive::rebuild(&mut s.features.themes);
    let mut rt = shown(s, 1100.0);
    press(&mut rt, "accent:violet");
    assert_eq!(rt.state.theme_color, "violet");
    assert!(rt.state.backend.calls().contains(&"app__config_set_values"));
}

#[test]
fn opening_the_page_reads_the_look_and_the_catalog() {
    let mut s = State::default();
    load::start(&mut s);
    load::catalog(&mut s);
    let calls = s.backend.calls();
    for call in ["app__community_theme_state_get", "app__community_theme_catalog_get"] {
        assert!(calls.contains(&call), "{call}");
    }
}

#[test]
fn an_older_projection_does_not_replace_a_newer_one() {
    let mut s = State::default();
    demo::demo_enabled(&mut s);
    let old = wire::Community { revision: 0, ..wire::Community::default() };
    load::apply_community(&mut s, old);
    assert!(derive::community_enabled(&s.features.themes));
}

#[test]
fn every_source_draws_wide_and_narrow() {
    for width in [880.0, 1400.0] {
        let mut s = State::default();
        demo::demo_background(&mut s);
        let rt = shown(s, width);
        assert!(rt.find("themes-background").is_some());
        let mut s = State::default();
        demo::demo_enabled(&mut s);
        let mut rt = shown(s, width);
        assert!(rt.find("themes-community").is_some());
        rt.state.features.themes.tab = model::Tab::Installed;
        rt.state.features.themes.css_open = true;
        rt.frame(0.0);
    }
}
