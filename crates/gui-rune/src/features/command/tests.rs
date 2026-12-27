use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::*;
use crate::state::Route;

fn window() -> Runtime<State> {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    s.route = Route::Feed;
    s.toggle_quick_search();
    let mut window = Runtime::new(s, crate::view, (1280.0, 800.0), Env::new(true, 1.0));
    for t in [0.0, 0.1, 0.2] {
        window.frame(t);
    }
    window
}

/// Puts `text` in the box as typing would.
fn type_in(window: &mut Runtime<State>, text: &str) {
    let text = text.to_owned();
    window.update(move |s, _tx| {
        s.features.command.query.text = text;
        typed(s);
    });
    window.frame(0.3);
}

fn names(window: &mut Runtime<State>) -> Vec<String> {
    let mut out = Vec::new();
    window.update(|s, _| out = s.features.command.items().map(|it| it.name.clone()).collect());
    out
}

fn press(window: &mut Runtime<State>, key: &str) {
    let center = window.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    window.pointer_down(center.0, center.1);
    window.pointer_up(center.0, center.1);
    window.frame(0.5);
}

fn with<T>(window: &mut Runtime<State>, read: impl FnOnce(&mut State) -> T) -> T {
    let mut out = None;
    window.update(|s, _| out = Some(read(s)));
    out.expect("ran")
}

#[test]
fn an_empty_box_suggests_joinable_friends_and_actions() {
    let mut window = window();
    let shown = names(&mut window);
    assert!(shown.iter().any(|name| name == "Miru"), "{shown:?}");
    assert!(shown.iter().any(|name| name == "Change status"), "{shown:?}");
    assert!(window.find("command-input").is_some());
}

#[test]
fn a_friend_is_found_and_the_way_to_vrchat_is_last() {
    let mut window = window();
    type_in(&mut window, "kes");
    let shown = names(&mut window);
    assert_eq!(shown.first().map(String::as_str), Some("Kestrel"), "{shown:?}");
    assert_eq!(shown.last().map(String::as_str), Some("Search VRChat for \u{201c}kes\u{201d}"));
}

#[test]
fn pages_settings_and_tools_are_found() {
    let mut window = window();
    type_in(&mut window, "screensh");
    let shown = names(&mut window);
    assert!(shown.iter().take(3).any(|name| name == "Screenshots"), "{shown:?}");
    type_in(&mut window, "theme");
    assert!(names(&mut window).iter().any(|name| name.contains("Theme")));
}

#[test]
fn choosing_a_page_goes_there_and_closes() {
    let mut window = window();
    type_in(&mut window, "vrchat log");
    press(&mut window, "command-row-0");
    let (open, route) = with(&mut window, |s| (s.quick_search_open, s.route));
    assert!(!open);
    assert_eq!(route, Route::VrchatLog);
}

#[test]
fn a_pasted_id_is_the_first_row() {
    let mut window = window();
    type_in(&mut window, "usr_00000000-0000-4000-8000-000000000001");
    press(&mut window, "command-row-0");
    let shown = with(&mut window, |s| s.dialog.active.as_ref().map(|it| it.entity_id.clone()));
    assert_eq!(shown.as_deref(), Some("usr_00000000-0000-4000-8000-000000000001"));
}

#[test]
fn searching_vrchat_carries_the_words_along() {
    let mut window = window();
    type_in(&mut window, "zzqx");
    press(&mut window, "command-row-0");
    let (route, query) = with(&mut window, |s| {
        (s.route, crate::features::worlds::discover_text(s).to_owned())
    });
    assert_eq!(route, Route::Search);
    assert_eq!(query, "zzqx");
}

#[test]
fn typing_asks_the_host_and_reopening_starts_over() {
    let mut window = window();
    type_in(&mut window, "miru");
    let calls = with(&mut window, |s| s.backend.calls());
    assert!(calls.contains(&"app__quick_search_query"), "{calls:?}");
    window.update(|s, _| s.toggle_quick_search());
    window.frame(0.6);
    window.update(|s, _| s.toggle_quick_search());
    for t in [0.7, 0.8] {
        window.frame(t);
    }
    assert_eq!(with(&mut window, |s| s.features.command.query.text.clone()), "");
}

#[test]
fn arrows_move_enter_opens_and_escape_and_ctrl_k_close() {
    let key = |key, cmd| KeyEvent { key, mods: Mods { cmd, ctrl: cmd, ..Mods::default() } };
    let mut window = window();
    type_in(&mut window, "vrchat");
    window.key(key(Key::Down, false));
    window.key(key(Key::Up, false));
    window.key(key(Key::Up, false));
    window.frame(0.4);
    let (at, count) = with(&mut window, |s| {
        (s.features.command.selected, s.features.command.count())
    });
    assert_eq!(at, count - 1, "up from the first row wraps to the last");
    window.key(key(Key::Enter, false));
    window.frame(0.5);
    assert_eq!(with(&mut window, |s| s.route), Route::Search);

    for closing in [key(Key::Escape, false), key(Key::Text("k".into()), true)] {
        window.update(|s, _| s.toggle_quick_search());
        for t in [0.6, 0.7] {
            window.frame(t);
        }
        window.key(closing);
        window.frame(0.8);
        assert!(!with(&mut window, |s| s.quick_search_open));
    }
}

#[test]
fn each_page_is_listed_once_and_no_setting_is_just_enable() {
    let all = super::catalog::build();
    let pages: Vec<_> = all.iter().map(|entry| &entry.item.target).collect();
    for tool in ["vrchat-log", "chatbox", "gallery"] {
        assert!(!pages.iter().any(|it| matches!(it, super::model::Target::Tool(key) if *key == tool)));
    }
    assert!(all.iter().any(|entry| entry.words.contains("vrchat-log")));
    let enable = crate::i18n::display("view.settings.discord_presence.discord_presence.enable");
    assert!(!all.iter().any(|entry| entry.item.name == enable), "a bare {enable}");
}

#[test]
fn a_short_word_is_not_looked_for_inside_others() {
    let mut window = window();
    type_in(&mut window, "nim");
    let shown = names(&mut window);
    assert_eq!(shown[0], "Nim");
    assert!(!shown.iter().any(|name| name.contains("minimized")), "{shown:?}");
    // Four letters say enough.
    type_in(&mut window, "nimi");
    assert!(names(&mut window).iter().any(|name| name.contains("minimized")));
}

#[test]
fn only_a_kept_world_is_called_a_favorite() {
    use super::model::Section;
    use vrcx_0_application::social::{
        QuickSearchEntityType, QuickSearchMatchedField, QuickSearchQueryOutput, QuickSearchQueryStatus,
        QuickSearchResult,
    };
    let world = |id: &str, name: &str| QuickSearchResult {
        id: id.into(),
        entity_type: QuickSearchEntityType::World,
        source: "local".into(),
        name: name.into(),
        subtitle: String::new(),
        image_url: String::new(),
        seed_data: None,
        memo: String::new(),
        note: String::new(),
        matched_field: QuickSearchMatchedField::Name,
        user_colour: String::new(),
    };
    let output = QuickSearchQueryOutput {
        status: QuickSearchQueryStatus::Ready,
        detail: String::new(),
        friends: Vec::new(),
        own_avatars: Vec::new(),
        favorite_avatars: Vec::new(),
        own_worlds: Vec::new(),
        favorite_worlds: vec![world("wrld_seen", "Blackout"), world("wrld_kept", "The Blackest Cat")],
        own_groups: Vec::new(),
        joined_groups: Vec::new(),
    };
    let mut window = window();
    type_in(&mut window, "black");
    let shown = with(&mut window, |s| {
        remote::land(&mut s.features.command.remote, output, |id| id == "wrld_kept");
        super::results::build(s)
    });
    let of = |section: Section| {
        let at = shown.iter().position(|group| group.section == section).expect("is shown");
        (at, shown[at].items.iter().map(|it| it.name.as_str()).collect::<Vec<_>>())
    };
    let (kept, seen) = (of(Section::FavoriteWorlds), of(Section::Worlds));
    assert_eq!((kept.1, seen.1), (vec!["The Blackest Cat"], vec!["Blackout"]));
    assert!(kept.0 < seen.0, "a favorite comes first");
}

#[test]
fn only_a_friend_in_the_game_is_asked_for_an_invite() {
    use super::model::{Item, Target};
    let mut friend = Item::new(Target::Entity(crate::entitydialog::Kind::User, "usr_1".into()), "Nim");
    friend.status = Some("ask me".into());
    let full_page = super::perform::second(&friend);
    friend.reachable = true;
    let ask = super::perform::second(&friend);
    assert_eq!(ask, Some(crate::i18n::display("dialog.user.actions.request_invite")));
    assert_ne!(full_page, ask);
}
