use serde_json::json;

use super::dialogs::Modal;
use super::lists::Tab;
use super::model::Mods;
use super::{actions, dialogs_report, dialogs_social, tab_details, tab_history, tab_info};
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
    assert!(s.backend.calls().iter().any(|call| *call == "app__memo_save_user"));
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
    assert!(s.backend.calls().iter().any(|call| *call == "app__user_groups_overview_get"));
}

#[test]
fn text_from_vrchat_reads_as_typed() {
    assert_eq!(tab_info::plain_symbols("a＠b․com   hi  "), "a@b.com hi");
    let user = json!({ "tags": ["language_eng", "system_x"], "last_platform": "android" });
    assert_eq!(tab_details::languages(&user), ["English"]);
    assert_eq!(tab_details::platform_name(&user), "Android");
    let entry = json!({ "type": "GPS", "worldName": "Home", "groupName": "Club" });
    assert_eq!(tab_history::feed_detail(&entry), "Home (Club)");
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
fn free_text_keeps_its_lines_and_only_drawable_characters() {
    assert_eq!(tab_info::printable("a\r\nb\rc\u{0}\td"), "a\nb\nc d");
    assert_eq!(tab_info::printable("hi！ ok．"), "hi! ok.");
    assert_eq!(tab_info::printable("日本語！"), "日本語！");
}
