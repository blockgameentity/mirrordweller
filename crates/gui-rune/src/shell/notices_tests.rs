use serde_json::{Value, json};

use super::*;
use crate::backend::events::Event;
use crate::store::Session;

fn hear(s: &mut State, name: &str, payload: Value) {
    let mut rt = rune::Runtime::new(
        std::mem::take(s),
        crate::view,
        (900.0, 600.0),
        rune::Env::new(true, 1.0),
    );
    let mut event = Some(Event { name: name.to_owned(), payload });
    rt.update(|s, tx| {
        if let Some(event) = event.take() {
            crate::features::dispatch(s, &event, tx);
        }
    });
    *s = rt.state.clone();
}

fn signed_in() -> State {
    let mut s = State { signed_in: true, ..State::default() };
    s.store.session = Some(Session {
        user_id: "usr_me".to_owned(),
        user: json!({ "id": "usr_me", "status": "active", "friends": ["usr_a"] }),
        ..Session::default()
    });
    s
}

fn said(s: &State) -> Vec<String> {
    s.ui.toasts.visible().map(|toast| toast.title.clone()).collect()
}

#[test]
fn a_change_to_the_own_user_reaches_the_session() {
    let mut s = signed_in();
    let patch = json!({ "status": "busy", "currentAvatar": "avtr_b", "friends": [] });
    hear(&mut s, "realtimeCurrentUserProjection", json!({ "patch": patch }));
    let user = &s.store.session.as_ref().expect("signed in").user;
    assert_eq!(user["status"], "busy");
    assert_eq!(crate::features::avatars::current_avatar(&s), "avtr_b");
    assert_eq!(user["friends"], json!(["usr_a"]), "a lone bucket is not a friend list");
}

#[test]
fn a_ready_queue_is_announced_and_stops_waiting() {
    let mut s = signed_in();
    let queued = json!({ "kind": "update", "instanceLocation": "wrld_a:1", "position": 3 });
    hear(&mut s, "realtimeInstanceQueueProjection", queued);
    assert_eq!(s.instance_queue, Some(3));
    let ready = json!({
        "kind": "ready", "instanceLocation": "wrld_a:1", "worldName": "Cafe", "position": -1,
    });
    hear(&mut s, "realtimeInstanceQueueProjection", ready);
    assert_eq!(s.instance_queue, None);
    assert!(slice::read(&s, |sh| sh.live.queue.is_null()));
    assert!(said(&s).iter().any(|line| line.contains("Cafe")), "{:?}", said(&s));
}

#[test]
fn debug_logging_and_crashes_are_said() {
    let mut s = signed_in();
    let outcome = json!({
        "kind": "debugLoggingOutcome",
        "payload": { "checkId": 1, "kind": "needsUserAction", "error": null },
    });
    hear(&mut s, "gameClientEvent", outcome.clone());
    assert!(s.ui.confirm.take().is_some());
    hear(&mut s, "gameClientEvent", outcome);
    assert!(s.ui.confirm.is_none(), "one check asks once");
    let crash = json!({
        "kind": "notification",
        "payload": { "level": "warning", "title": "VRChat crash detected", "message": "Again" },
    });
    hear(&mut s, "gameClientEvent", crash);
    assert_eq!(said(&s), ["VRChat crash detected: Again"]);
}

#[test]
fn another_accounts_game_is_warned_about_once() {
    let mut s = signed_in();
    let account = json!({ "userId": "usr_other", "displayName": "Kit" });
    slice::edit(&mut s, |sh| {
        sh.live.ancillary =
            json!({ "gameIsolationState": { "enabled": false, "localGameAccount": account } });
    });
    isolation_account(&mut s);
    isolation_account(&mut s);
    assert_eq!(said(&s).len(), 1);
    assert!(said(&s)[0].contains("Kit"));
    slice::edit(&mut s, |sh| sh.live.ancillary["gameIsolationState"]["enabled"] = true.into());
    isolation_account(&mut s);
    assert!(said(&s).is_empty(), "turning isolation on takes the warning down");
}
