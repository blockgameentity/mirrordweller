use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::json;

use super::model::{self, MediaField, Preset};
use super::state::Tab;
use crate::state::State;

fn signed_in() -> State {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    super::demo(&mut s);
    s
}

fn window(s: State) -> Runtime<State> {
    let mut window = Runtime::new(s, crate::view, (880.0, 560.0), Env::new(true, 1.0));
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

#[test]
fn saving_languages_keeps_the_leading_ones_and_re_adds_the_rest_in_order() {
    let now = ["eng".to_owned(), "jpn".to_owned()];
    let next = ["eng".to_owned(), "fra".to_owned(), "jpn".to_owned()];
    let (remove, add) = model::language_changes(&now, &next);
    assert_eq!(remove, ["language_jpn"]);
    assert_eq!(add, ["language_fra", "language_jpn"]);
    assert_eq!(model::language_changes(&now, &now), (Vec::new(), Vec::new()));
}

#[test]
fn presets_keep_the_stored_form_react_wrote() {
    let raw = r#"[{"status":"join me","statusDescription":"hi"},{"status":"busy"}]"#;
    let presets = model::parse_presets(raw);
    assert_eq!(presets[1], Preset { status: "busy".into(), text: None });
    assert_eq!(model::parse_presets(&model::presets_json(&presets)), presets);
}

#[test]
fn the_banner_update_names_what_was_picked() {
    let endpoint = "https://api.vrchat.cloud/api/1/";
    assert_eq!(
        model::media_update(MediaField::Banner, endpoint, "file_a"),
        json!({ "bannerType": "customImage",
                "bannerCustomUrl": "https://api.vrchat.cloud/api/1/file/file_a/1" })
    );
    assert_eq!(
        model::media_update(MediaField::Banner, endpoint, ""),
        json!({ "bannerType": "avatarBanner" })
    );
    assert_eq!(model::media_update(MediaField::Icon, endpoint, ""), json!({ "userIcon": "" }));
    assert_eq!(model::color_update("#2CC968")["bannerColor"], "2cc968");
}

#[test]
fn only_a_moderator_may_choose_to_look_offline() {
    let plain = json!({ "tags": [] });
    let moderator = json!({ "tags": ["admin_moderator"] });
    assert_eq!(model::statuses(&plain).len(), 4);
    assert_eq!(model::statuses(&moderator).last().map(|s| s.0), Some("offline"));
}

#[test]
fn the_status_dialog_starts_from_the_account_and_updates_it() {
    let mut s = signed_in();
    s.ui.open = Some("status".into());
    let mut window = window(s);
    assert_eq!(window.state.features.selfprofile.status.status, "ask me");
    press(&mut window, "status-busy");
    press(&mut window, "preset-0");
    let draft = &window.state.features.selfprofile.status;
    assert_eq!((draft.status.as_str(), draft.text.text.as_str()), ("join me", "come hang out"));
    press(&mut window, "status-update");
    let calls = window.state.backend.calls();
    assert!(calls.contains(&"app__vrchat_current_user_update"), "{calls:?}");
}

#[test]
fn closing_an_edited_profile_asks_first() {
    let mut s = signed_in();
    s.ui.open = Some("selfprofile".into());
    let mut window = window(s);
    assert!(!window.state.features.selfprofile.dirty());
    window.update(|s: &mut State, _| {
        if let Some(draft) = s.features.selfprofile.editor.details.as_mut() {
            draft.pronouns = rune::TextEdit::new("she/they".to_owned());
        }
    });
    window.frame(2.0);
    assert!(window.state.features.selfprofile.dirty());
    window.update(|s: &mut State, _| super::editor::close(s));
    assert!(window.state.ui.confirm.is_some());
    assert!(window.state.ui.is_open("selfprofile"));
}

#[test]
fn every_tab_of_the_editor_draws() {
    for tab in [
        Tab::Details,
        Tab::Pictures,
        Tab::Decorations,
        Tab::Background,
        Tab::Badges,
        Tab::Settings,
        Tab::Account,
    ] {
        let mut s = signed_in();
        s.ui.open = Some("selfprofile".into());
        s.features.selfprofile.editor.tab = tab;
        window(s);
    }
}

/// Picks a row of the Ctrl K panel by typing its name.
fn from_panel(window: &mut Runtime<State>, words: &str) {
    window.update(|s: &mut State, _| s.toggle_quick_search());
    window.frame(4.0);
    window.frame(5.0);
    window.key(key(Key::Text(words.into())));
    window.frame(6.0);
    window.key(key(Key::Enter));
    window.frame(7.0);
    window.frame(8.0);
}

fn key(key: Key) -> KeyEvent {
    KeyEvent { key, mods: Mods::default() }
}

fn escape(window: &mut Runtime<State>) {
    window.key(key(Key::Escape));
    window.frame(9.0);
    window.frame(10.0);
}

fn asked(window: &Runtime<State>, call: &str) -> usize {
    window.state.backend.calls().iter().filter(|made| **made == call).count()
}

#[test]
fn change_status_from_the_panel_opens_loads_and_closes() {
    let mut window = window(signed_in());
    // The shell has read the config rows once already; count what opening adds.
    let before = asked(&window, "app__config_list_values");
    // Twice, so a second opening loads again.
    for opening in 1..=2 {
        from_panel(&mut window, "change status");
        assert!(window.state.ui.is_open("status"));
        assert!(window.find("status-update").is_some());
        assert!(window.find("editor-body").is_none());
        assert_eq!(asked(&window, "app__config_list_values"), before + opening);
        escape(&mut window);
        assert_eq!(window.state.ui.open, None);
    }
    from_panel(&mut window, "change status");
    press(&mut window, "status-cancel");
    assert_eq!(window.state.ui.open, None);
}

#[test]
fn edit_profile_from_the_panel_opens_loads_and_closes() {
    let mut window = window(signed_in());
    for opening in 1..=2 {
        from_panel(&mut window, "edit profile");
        assert!(window.state.ui.is_open("selfprofile"));
        assert!(window.find("editor-body").is_some());
        assert!(window.find("status-update").is_none());
        assert_eq!(asked(&window, "app__vrchat_user_profile_get"), opening);
        assert_eq!(asked(&window, "app__vrchat_config_get"), opening);
        escape(&mut window);
        assert_eq!(window.state.ui.open, None);
    }
}

#[test]
fn unsaved_edits_survive_a_switch_and_go_when_discarded() {
    let mut s = signed_in();
    s.ui.open = Some("selfprofile".into());
    let mut window = window(s);
    let pronouns = |window: &Runtime<State>| {
        let draft = window.state.features.selfprofile.editor.details.as_ref();
        draft.map(|draft| draft.pronouns.text.clone())
    };
    let saved = pronouns(&window);
    window.update(|s: &mut State, _| {
        if let Some(draft) = s.features.selfprofile.editor.details.as_mut() {
            draft.pronouns = rune::TextEdit::new("she/they".to_owned());
        }
    });
    window.frame(4.0);
    press(&mut window, "profile-status");
    assert!(window.state.ui.is_open("status"));
    escape(&mut window);
    from_panel(&mut window, "edit profile");
    assert_eq!(pronouns(&window).as_deref(), Some("she/they"));
    window.update(|s: &mut State, _| super::editor::close(s));
    window.frame(11.0);
    press(&mut window, "confirm-action");
    window.frame(11.0);
    assert_eq!(window.state.ui.open, None);
    assert_eq!(pronouns(&window), saved);
}

#[test]
fn the_account_entry_opens_on_its_tab_and_warns_only_in_bad_standing() {
    let mut s = signed_in();
    assert!(super::standing_warning(&s).is_none());
    if let Some(session) = s.store.session.as_mut() {
        session.user["accountStanding"] = json!("restricted");
    }
    assert!(super::standing_warning(&s).is_some());
    let mut window = window(s);
    for _ in 0..2 {
        window.update(super::open_account);
        window.frame(4.0);
        window.frame(5.0);
        assert!(window.state.ui.is_open("selfprofile"));
        assert_eq!(window.state.features.selfprofile.editor.tab, Tab::Account);
        escape(&mut window);
        assert_eq!(window.state.ui.open, None);
    }
}

#[test]
fn a_badge_opens_its_picture_and_escape_closes_only_that() {
    let mut s = signed_in();
    if let Some(session) = s.store.session.as_mut() {
        session.user["badges"] = json!([{ "badgeId": "bdg_a", "badgeName": "Supporter",
            "badgeImageUrl": "https://example.invalid/a.png", "showcased": true }]);
    }
    super::demo_dialog(&mut s, "badges");
    let mut window = window(s);
    press(&mut window, "badge-picture-bdg_a");
    assert!(window.find("badge-preview").is_some());
    escape(&mut window);
    assert!(window.find("badge-preview").is_none());
    assert!(window.state.ui.is_open("selfprofile"));
}
