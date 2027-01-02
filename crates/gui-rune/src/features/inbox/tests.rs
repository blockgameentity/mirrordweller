use serde_json::{Value, json};

use super::actions::{self, Act};
use super::model::Note;
use super::{load, ops, store, view};
use crate::i18n;
use crate::state::State;

fn run(state: State, f: impl FnOnce(&mut State, &mut rune::Tx) + 'static) -> State {
    let mut rt =
        rune::Runtime::new(state, crate::view, (1000.0, 700.0), rune::Env::new(true, 1.0));
    let mut f = Some(f);
    rt.update(|s, tx| {
        if let Some(f) = f.take() {
            f(s, tx);
        }
    });
    rt.state.clone()
}

fn note(id: &str, kind: &str, at: &str) -> Value {
    json!({
        "id": id, "type": kind, "version": 1, "createdAt": at, "seen": false,
        "senderUserId": "usr_b", "senderUsername": "Bo", "responses": [], "details": {},
    })
}

fn keys(row: &Value) -> Vec<String> {
    actions::offered(Note(row), "usr_me", true, load::now()).iter().map(Act::key).collect()
}

#[test]
fn each_kind_offers_its_answers() {
    let at = "2026-01-01T00:00:00Z";
    assert_eq!(keys(&note("a", "friendRequest", at)), ["accept", "hide", "mark-seen"]);
    assert_eq!(
        keys(&note("a", "requestInvite", at)),
        ["invite", "hide", "decline-with-message", "mark-seen"]
    );
    assert_eq!(keys(&note("a", "invite", at)), ["hide", "decline-with-message", "mark-seen"]);
    let mut there = note("a", "invite", at);
    there["details"] = json!({ "worldId": "wrld_1:2" });
    assert_eq!(keys(&there)[0], "join");
    let mut mine = note("a", "invite", at);
    mine["senderUserId"] = "usr_me".into();
    assert!(keys(&mine).is_empty());
}

#[test]
fn a_notice_that_asks_for_nothing_is_put_away_not_declined() {
    let mut badge = note("a", "badge.earned", "2026-01-01T00:00:00Z");
    assert_eq!(keys(&badge), ["hide"]);
    let decline = i18n::display("view.notification.actions.decline");
    assert_ne!(Act::Hide.label("badge.earned"), decline);
    assert_eq!(Act::Hide.label("requestInvite"), decline);
    // Its own way to go away is enough.
    badge["responses"] = json!([{ "type": "delete", "data": "", "text": "Dismiss" }]);
    let offered = keys(&badge);
    assert_eq!(offered.len(), 1);
    assert!(offered[0].starts_with("response:delete"));
}

#[test]
fn a_live_update_keeps_what_the_row_already_knew() {
    let mut rows = vec![note("a", "invite", "2026-01-01T00:00:00Z")];
    let defaults = Some(json!({ "seen": false }));
    store::upsert(&mut rows, json!({ "id": "a", "message": "hi" }), defaults.clone());
    assert_eq!(rows.len(), 1);
    assert_eq!(Note(&rows[0]).str("senderUsername"), "Bo");
    assert_eq!(Note(&rows[0]).str("message"), "hi");
    let newer = json!({ "id": "b", "type": "boop", "createdAt": "2026-02-01T00:00:00Z" });
    store::upsert(&mut rows, newer, defaults);
    assert_eq!(Note(&rows[0]).id(), "b");
    assert_eq!(rows[0]["seen"], false);
}

fn signed_in(rows: Vec<Value>) -> State {
    let mut s = State::default();
    s.features.inbox.user = "usr_me".to_owned();
    s.features.inbox.rows = rows;
    s
}

#[test]
fn live_rows_are_counted_as_unread() {
    let s = run(signed_in(Vec::new()), |s, _tx| {
        let friend = note("a", "friendRequest", "2026-01-01T00:00:00Z");
        load::projection(s, &json!({ "upserts": [{ "notification": friend }] }));
    });
    assert_eq!(s.notification_unseen, 1);
    let s = run(s, |s, _tx| load::projection(s, &json!({ "seenIds": ["a"] })));
    assert_eq!(s.notification_unseen, 0);
}

#[test]
fn only_what_can_be_answered_is_in_the_first_part() {
    let now = load::now();
    let invite = note("a", "invite", "2026-01-01T00:00:00Z");
    assert!(view::needs_answer(Note(&invite), "usr_me", now));
    let mut old = invite.clone();
    old["expired"] = true.into();
    assert!(!view::needs_answer(Note(&old), "usr_me", now));
    let boop = note("b", "boop", "2026-01-01T00:00:00Z");
    assert!(!view::needs_answer(Note(&boop), "usr_me", now));
}

#[test]
fn marking_everything_read_asks_vrchat_and_counts() {
    let rows = vec![note("a", "friendRequest", "2026-01-01T00:00:00Z")];
    let s = run(signed_in(rows), |s, _tx| ops::mark_all(s));
    assert_eq!(s.features.inbox.progress, Some((0, 1)));
    assert!(s.backend.calls().contains(&"app__notification_mark_seen_batch"));
    assert_eq!(s.notification_unseen, 0);
}

#[test]
fn the_filter_and_the_first_part_count_the_same() {
    let at = "2026-01-01T00:00:00Z";
    let mut mine = note("e", "invite", at);
    mine["senderUserId"] = "usr_me".into();
    let rows = vec![
        note("a", "friendRequest", at),
        note("b", "invite", at),
        note("c", "boop", at),
        note("d", "group.joinRequest", at),
        mine,
    ];
    let mut s = signed_in(rows);
    s.store.session = Some(crate::store::Session { user_id: "usr_me".into(), ..Default::default() });
    let now = load::now();
    let all = view::typed(&s);
    let filtered: Vec<String> = all
        .iter()
        .filter(|n| view::quick_match(**n, super::Quick::Action, "usr_me", now))
        .map(|n| n.id())
        .collect();
    let first: Vec<String> =
        all.iter().filter(|n| view::needs_answer(**n, "usr_me", now)).map(|n| n.id()).collect();
    assert_eq!(filtered, first);
    assert_eq!(first.len(), 2);
}

#[test]
fn an_invite_is_asked_about_before_it_is_sent() {
    let mut s = State::default();
    crate::demo::fill(&mut s);
    s.features.inbox.rows = vec![note("a", "requestInvite", "2026-01-01T00:00:00Z")];
    if let Some(session) = s.store.session.as_mut() {
        session.user["location"] = "wrld_1:2".into();
    }
    let s = run(s, |s, _tx| super::ops_answers::send_invite(s, "a"));
    assert!(s.ui.confirm.is_some());
    assert!(!s.backend.calls().contains(&"app__notification_request_invite_accept"));
}

#[test]
fn a_boop_shows_its_emoji_or_says_its_name() {
    let boop = |emoji: &str, said: &str| {
        json!({ "type": "boop", "version": 2, "message": said, "imageUrl": emoji,
            "details": { "emojiId": emoji } })
    };
    let known = boop("default_in_love", "Ami Booped You! in_love");
    assert_eq!(Note(&known).emoji_url(), "https://wiki-files.vrchat.com/Inlove.webp");
    assert_eq!(Note(&known).body(), "");
    let new = boop("default_some_new_one", "Ami Booped You! some_new_one");
    assert_eq!(Note(&new).emoji_url(), "");
    assert_eq!(Note(&new).body(), "some new one");
}
