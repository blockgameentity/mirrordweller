use rune::Tx;
use serde_json::{json, Value};

use super::*;
use crate::store::Presence;

fn hear(s: &mut State, name: &str, payload: Value) {
    let event = Event { name: name.to_owned(), payload };
    on_event(s, &event, &mut Tx::default());
}

fn signed_in() -> State {
    let mut s = State::default();
    hear(
        &mut s,
        "authenticatedSessionProjection",
        json!({ "revision": 1, "session": { "userId": "usr_me", "displayName": "Me" } }),
    );
    s
}

fn friend(id: &str, rev: u64, kind: &str, tag: &str) -> Value {
    json!({
        "userId": id,
        "record": { "displayName": id, "status": "active" },
        "presence": {
            "rev": rev,
            "view": { "kind": kind, "place": { "location": { "tag": tag } } }
        }
    })
}

#[test]
fn a_session_signs_in_and_its_end_clears_the_account() {
    let mut s = signed_in();
    assert!(s.signed_in);
    assert_eq!(s.store.me(), "usr_me");
    hear(
        &mut s,
        "realtimeFriendProjection",
        json!({ "baselineRevision": 0, "patches": [friend("usr_a", 1, "active", "")] }),
    );
    assert_eq!(s.store.roster.online_count(), 1);
    hear(&mut s, "authenticatedSessionProjection", json!({ "revision": 2, "session": null }));
    assert!(s.store.session.is_none());
    assert!(s.store.roster.friends.is_empty());
}

#[test]
fn a_late_session_event_is_dropped() {
    let mut s = signed_in();
    hear(&mut s, "authenticatedSessionProjection", json!({ "revision": 0, "session": null }));
    assert_eq!(s.store.me(), "usr_me");
}

#[test]
fn an_older_presence_never_wins_and_a_removal_drops_the_friend() {
    let mut s = signed_in();
    let place = "wrld_4432ea9b-729c-46e3-8eaf-846aa0a37fdd:123~region(eu)";
    let patch = |friend: Value| json!({ "baselineRevision": 0, "patches": [friend] });
    hear(&mut s, "realtimeFriendProjection", patch(friend("usr_a", 5, "online", place)));
    hear(&mut s, "realtimeFriendProjection", patch(friend("usr_a", 4, "offline", "offline")));
    assert_eq!(s.store.roster.friends["usr_a"].instance(), Some(place));
    assert_eq!(s.store.roster.by_instance().len(), 1);
    hear(&mut s, "realtimeFriendProjection", patch(friend("usr_a", 6, "offline", "offline")));
    assert_eq!(s.store.roster.friends["usr_a"].presence, Presence::Offline);
    hear(
        &mut s,
        "realtimeFriendProjection",
        json!({ "baselineRevision": 0, "patches": [], "removals": ["usr_a"] }),
    );
    assert!(s.store.roster.friends.is_empty());
}

#[test]
fn a_status_message_does_not_send_a_friend_back_to_where_the_list_had_them() {
    let mut s = signed_in();
    let (from, to) = ("wrld_4432ea9b-729c-46e3-8eaf-846aa0a37fdd:1", "wrld_4432ea9b-729c-46e3-8eaf-846aa0a37fdd:2");
    let phase = json!({
        "userId": s.store.me(),
        "runId": 1,
        "friendBaselineRevision": 1,
        "friendBaseline": { "snapshot": {
            "friendsById": { "usr_a": { "displayName": "a" } },
            "presenceById": { "usr_a": { "rev": 1, "view": {
                "kind": "online",
                "place": { "location": { "tag": "traveling" }, "travelingTo": { "tag": from } }
            } } }
        } }
    });
    hear(&mut s, "authenticatedRuntimePhase", phase.clone());
    assert_eq!(s.store.roster.friends["usr_a"].heading, from);
    // The runtime counts the lists of its connection from 0.
    let arrived = json!({ "generation": 1, "baselineRevision": 0, "patches": [friend("usr_a", 2, "online", to)] });
    hear(&mut s, "realtimeFriendProjection", arrived);
    hear(&mut s, "authenticatedRuntimePhase", phase);
    let friend = &s.store.roster.friends["usr_a"];
    assert_eq!((friend.instance(), friend.heading.as_str()), (Some(to), ""));
}

#[test]
fn a_new_connection_starts_over_and_an_old_one_is_not_heard() {
    let mut s = signed_in();
    let mut patch = |generation: u64, friend: Value| {
        hear(&mut s, "realtimeFriendProjection", json!({ "generation": generation, "patches": [friend] }));
        s.store.roster.friends["usr_a"].presence.clone()
    };
    assert_eq!(patch(1, friend("usr_a", 9, "active", "")), Presence::Website);
    assert_eq!(patch(2, friend("usr_a", 0, "offline", "")), Presence::Offline);
    assert_eq!(patch(1, friend("usr_a", 10, "active", "")), Presence::Offline);
}

#[test]
fn a_retry_does_not_blank_friends_already_shown() {
    let mut s = signed_in();
    let phase = |status: &str, error: &str| {
        json!({ "userId": "usr_me", "runId": 1,
                "friends": { "status": status, "lastError": error } })
    };
    hear(&mut s, "authenticatedRuntimePhase", phase("running", ""));
    assert_eq!(s.store.roster.load, Load::Loading);
    hear(&mut s, "authenticatedRuntimePhase", phase("failed", "timed out"));
    assert_eq!(s.store.roster.load, Load::Failed("timed out".into()));
    s.store.roster.load = Load::Ready;
    hear(&mut s, "authenticatedRuntimePhase", phase("failed", "timed out"));
    assert_eq!(s.store.roster.load, Load::Ready);
}
