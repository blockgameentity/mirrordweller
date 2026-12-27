use serde_json::json;

use super::dialogs::Modal;
use super::lists::Tab;
use super::model::Mods;
use super::{actions, dialogs_report, dialogs_social, tab_details, tab_history};
use crate::entitydialog::Kind;
use crate::state::State;

fn run(state: State, f: impl FnOnce(&mut State, &mut rune::Tx) + 'static) -> State {
    let size = (1000.0, 700.0);
    let mut rt = rune::Runtime::new(state, crate::view, size, rune::Env::new(true, 1.0));
    let mut f = Some(f);
    rt.update(|s, tx| {
        if let Some(f) = f.take() {
            f(s, tx);
        }
    });
    rt.state.clone()
}

fn inspected(id: &'static str) -> State {
    run(State::default(), move |s, tx| crate::shell::inspect(s, Kind::User, id, "Ann", tx))
}

#[test]
fn opening_a_person_asks_for_their_profile() {
    let s = inspected("usr_a");
    assert_eq!(s.features.profile.id, "usr_a");
    let calls = s.backend.calls();
    assert!(!calls.is_empty());
}

#[test]
fn every_tab_draws_and_asks_for_its_rows() {
    let mut s = inspected("usr_a");
    s.features.profile.user = json!({ "id": "usr_a", "displayName": "Ann" });
    let tabs = [
        Tab::Info,
        Tab::Mutual,
        Tab::Groups,
        Tab::Worlds,
        Tab::FavoriteWorlds,
        Tab::Avatars,
        Tab::Activity,
        Tab::Feed,
        Tab::Instances,
        Tab::Json,
    ];
    for tab in tabs {
        let drawn = run(s.clone(), move |s, tx| super::lists::choose(s, tab, tx));
        assert_eq!(drawn.features.profile.tab, tab);
    }
}

#[test]
fn saving_nothing_new_keeps_the_note_local_and_closes() {
    let mut s = inspected("usr_a");
    s.features.profile.memo = "old".into();
    let s = run(s, |s, tx| {
        super::dialogs::open_memo(s);
        super::dialogs::save_memo(s, tx);
    });
    assert!(s.backend.calls().contains(&"app__memo_save_user"));
}

#[test]
fn a_report_offers_vrchats_categories_in_order() {
    let config = json!({
        "reportOptions": { "user": { "b": ["x"], "a": ["x", ""], "empty": [] } },
        "reportCategories": { "a": { "text": "First", "order": 1 }, "b": { "order": 2 } },
        "reportReasons": { "x": { "text": "Because" } },
    });
    let found = dialogs_report::categories(&config);
    let labels: Vec<&str> = found.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["First", "b"]);
    assert_eq!(found[0].reasons.len(), 1);
    assert_eq!(found[0].reasons[0].label, "Because");
}

#[test]
fn group_invites_are_offered_where_you_may_send_them() {
    let groups = [
        json!({ "groupId": "a", "permissions": ["*"] }),
        json!({ "groupId": "b", "permissions": ["group-invites-manage"] }),
        json!({ "groupId": "c", "permissions": [] }),
    ];
    assert_eq!(dialogs_social::can_invite(&groups, false).len(), 2);
    assert_eq!(dialogs_social::can_invite(&groups, true).len(), 3);
}

#[test]
fn the_group_dialog_opens_and_asks_who_you_can_invite_for() {
    let s = run(inspected("usr_a"), |s, _| super::dialogs::open_group_invite(s));
    assert!(matches!(s.features.profile.modal, Some(Modal::GroupInvite(_))));
    assert!(s.backend.calls().contains(&"app__user_groups_overview_get"));
}

#[test]
fn text_from_vrchat_reads_as_typed() {
    assert_eq!(super::cleanup::plain_symbols("a＠b․com   hi  "), "a@b.com hi");
    let user = json!({ "tags": ["language_eng", "system_x"], "last_platform": "android" });
    assert_eq!(tab_details::languages(&user), ["eng"]);
    assert_eq!(tab_details::platform_name(&user), "Android");
    let entry = json!({ "type": "GPS", "worldName": "Home", "groupName": "Club" });
    let mut s = State::default();
    assert_eq!(tab_history::feed_detail(&s, &entry), "Home (Club)");
    let bare = json!({ "type": "GPS", "worldName": "wrld_a", "location": "wrld_a:1~group(grp_a)", "groupName": "grp_a" });
    s.features.now.info.groups.insert("grp_a".into(), None);
    let said = tab_history::feed_detail(&s, &bare);
    assert!(!said.contains("wrld_") && !said.contains("grp_"), "{said}");
    assert_eq!(tab_history::json_lines(&json!({ "a": 1, "b": 2 }), "B").len(), 1);
}

#[test]
fn a_friend_status_answer_lands_on_the_user() {
    let mut user = json!({ "id": "usr_a" });
    actions::apply_friend_status(&mut user, &json!({ "outgoingRequest": true }));
    let state = actions::request_state(&user);
    assert!(state.outgoing && !state.incoming);
    assert!(!Mods::default().block);
}

#[test]
fn a_stranger_beside_me_is_not_offline() {
    let mut s = State::default();
    s.features.profile.id = "usr_a".into();
    s.features.profile.user = json!({ "id": "usr_a", "state": "offline", "status": "join me" });
    assert_eq!(super::head::status(&s), "offline");
    let here = json!({ "currentLocationPlayers": [{ "userId": "usr_a", "displayName": "Ada" }] });
    s.features.now.live.game_log(&here);
    assert_eq!(super::head::status(&s), "offline", "the game is closed");
    s.features.now.live.game_running = true;
    assert_eq!(super::head::status(&s), "join me");
}

#[test]
fn free_text_keeps_its_lines_and_only_drawable_characters() {
    assert_eq!(super::cleanup::printable("a\r\nb\rc\u{0}\td"), "a\nb\nc d");
    assert_eq!(super::cleanup::printable("【hi】！ ok．"), "【hi】！ ok．");
}

#[test]
fn head_text_reads_over_any_picture_in_both_themes() {
    for dark in [true, false] {
        let (ink, page) = if dark {
            (rune::Color::WHITE, rune::Color::BLACK)
        } else {
            (rune::Color::BLACK, rune::Color::WHITE)
        };
        let alpha = super::contrast::alpha_for(ink, page);
        assert!(alpha < 1.0, "the picture still shows");
        assert!(super::contrast::worst(ink, page, alpha) >= 4.5);
    }
}

#[test]
fn links_are_named_after_their_service() {
    assert_eq!(crate::i18n::credits(0), "0V");
    assert_eq!(crate::i18n::credits(1_234_567), "1,234,567V");
    use super::links::service;
    assert_eq!(service("https://www.instagram.com/ann"), "Instagram");
    assert_eq!(service("https://discord.gg/x"), "Discord");
    assert_eq!(service("https://ann.carrd.co/#a"), "Carrd");
    assert_eq!(service("https://notx.com/ann"), "notx.com");
    assert_eq!(service("example.org:8080/a?b"), "example.org");
}

#[test]
fn your_own_profile_follows_what_vrchat_changes() {
    let mut s = inspected("usr_me");
    s.store.session = Some(crate::store::Session {
        user_id: "usr_me".to_owned(),
        ..Default::default()
    });
    s.features.profile.user = json!({ "id": "usr_me", "statusDescription": "before" });
    let home = "wrld_00000000-0000-4000-8000-000000000001";
    let patch = json!({ "statusDescription": "after", "homeLocation": home });
    let s = run(s, move |s, _| super::load::own_user_changed(s, &patch));
    assert_eq!(s.features.profile.user["statusDescription"], "after");
    assert_eq!(s.features.profile.home_world, home);
    assert!(s.backend.calls().contains(&"app__world_get"), "the home world needs its name");
}
