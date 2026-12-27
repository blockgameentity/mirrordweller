//! What a phone shows again once what was opened is closed.

use rune::Runtime;

use super::{press, window_sized};
use crate::entitydialog::Kind;
use crate::state::{Route, State};

fn top_of_the_list(window: &Runtime<State>) -> f32 {
    window.presented("friends-rows").expect("the friends list").0[1]
}

fn settle(window: &mut Runtime<State>, from: f64) {
    for step in 0..6 {
        window.frame(from + f64::from(step) * 0.5);
    }
}

#[test]
fn a_list_is_where_it_was_left() {
    // Too low for all of the friends.
    let mut window = window_sized(390.0, 420.0, Route::Feed);
    press(&mut window, "toggle-dock");
    settle(&mut window, 4.0);
    let start = top_of_the_list(&window);
    window.wheel(200.0, 300.0, -120.0);
    settle(&mut window, 8.0);
    let left = top_of_the_list(&window);
    assert!(left < start - 50.0, "the list scrolled: {start} to {left}");

    let id = window.state.store.roster.friends.keys().next().cloned().expect("a friend");
    window.update(|s: &mut State, tx| crate::shell::inspect(s, Kind::User, &id, "Miru", tx));
    settle(&mut window, 12.0);
    assert!(crate::shell::full_page(&window.state));
    window.update(|s: &mut State, _| crate::shell::close_detail(s));
    settle(&mut window, 16.0);
    assert!(!crate::shell::full_page(&window.state));
    assert!((top_of_the_list(&window) - left).abs() < 1.0, "the list moved while a friend was open");
}

#[test]
fn a_friend_opened_from_a_wide_window_leaves_the_list_alone() {
    let mut window = window_sized(1920.0, 420.0, Route::Feed);
    let start = top_of_the_list(&window);
    window.wheel(1800.0, 300.0, -120.0);
    settle(&mut window, 4.0);
    let left = top_of_the_list(&window);
    assert!(left < start - 50.0, "the list scrolled: {start} to {left}");
    let id = window.state.store.roster.friends.keys().next().cloned().expect("a friend");
    window.update(|s: &mut State, tx| crate::shell::inspect(s, Kind::User, &id, "Miru", tx));
    settle(&mut window, 8.0);
    assert!((top_of_the_list(&window) - left).abs() < 1.0, "opening a friend moved the list");
}

#[test]
fn a_phone_says_whose_side_of_it_is_open() {
    let mut window = window_sized(390.0, 844.0, Route::FriendList);
    let id = window.state.store.roster.friends.keys().next().cloned().expect("a friend");
    let people = crate::section::Section::People.label();
    let friends = crate::i18n::display("app.routes.friends");
    let heading = |window: &Runtime<State>| crate::shell::page::heading(&window.state);

    // Opened from the page: still that page's section, and the button brings the friends.
    window.update(|s: &mut State, tx| crate::shell::inspect(s, Kind::User, &id, "Miru", tx));
    settle(&mut window, 4.0);
    assert_eq!(heading(&window), people);
    assert!(!crate::shell::panel::friends_under(&window.state));
    press(&mut window, "toggle-dock");
    settle(&mut window, 8.0);
    assert!(!window.state.dialog.is_open() && window.find("friends-rows").is_some());
    assert_eq!(heading(&window), friends);

    // Opened from the friends' list: back to it, and only then away.
    window.update(|s: &mut State, tx| crate::shell::inspect(s, Kind::User, &id, "Miru", tx));
    settle(&mut window, 12.0);
    assert_eq!(heading(&window), friends);
    assert!(crate::shell::panel::friends_under(&window.state));
    press(&mut window, "toggle-dock");
    settle(&mut window, 16.0);
    assert!(!window.state.dialog.is_open() && window.find("friends-rows").is_some());
    press(&mut window, "toggle-dock");
    settle(&mut window, 20.0);
    assert!(window.find("friends-rows").is_none());
    assert_eq!(heading(&window), people);
}

#[test]
fn only_what_takes_the_place_of_the_list_leads_back_to_it() {
    let leads_back = |width: f32, wide: bool| {
        let mut window = window_sized(width, 800.0, Route::Feed);
        let id = window.state.store.roster.friends.keys().next().cloned().expect("a friend");
        window.update(|s: &mut State, tx| crate::shell::inspect(s, Kind::User, &id, "Miru", tx));
        window.update(|s: &mut State, _| s.ui.detail_wide = wide);
        settle(&mut window, 4.0);
        crate::shell::panel::friends_under(&window.state)
    };
    assert!(leads_back(1366.0, false));
    assert!(!leads_back(1366.0, true));
    assert!(!leads_back(1920.0, false));
}
