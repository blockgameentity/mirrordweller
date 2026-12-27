//! Applying the runtime's events to the store.

use rune::Tx;
use serde_json::Value;

use super::{Favorites, Friend, Load, Session, Store};
use crate::backend::events::Event;
use crate::state::State;

/// Keeps the store current. It runs before every other listener, so a feature
/// that hears the same event already sees the new facts.
pub fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    let payload = &event.payload;
    match event.name.as_str() {
        "authenticatedSessionProjection" => session(&mut s.store, payload),
        "authenticatedRuntimePhase" => phase(&mut s.store, payload),
        "realtimeFriendProjection" => friends(&mut s.store, payload),
        "realtimeCurrentUserProjection" => current_user(&mut s.store, &payload["patch"]),
        "runtimeGroupInstancesProjection" => s.store.closed.learn(&payload["instances"]),
        "updateIsGameRunning" => {
            s.store.connection.game_running = flag(payload, "isGameRunning");
            s.store.connection.steamvr_running = flag(payload, "isSteamVRRunning");
        }
        "vrcStatus" => {
            s.store.connection.indicator = text(payload, "indicator");
            s.store.connection.summary = text(payload, "summary");
        }
        _ => {}
    }
    let was_signed_in = s.signed_in;
    s.signed_in = s.store.session.is_some() || !s.backend.is_online() && s.signed_in;
    if s.signed_in != was_signed_in {
        crate::features::desktop::app::poke();
    }
}

fn session(store: &mut Store, payload: &Value) {
    let revision = number(payload, "revision");
    if store.session.as_ref().is_some_and(|current| current.revision > revision) {
        return;
    }
    let Some(session) = payload.get("session").filter(|session| session.is_object()) else {
        let (connection, roster) = (std::mem::take(&mut store.connection), store.roster.emptied());
        *store = Store { connection, roster, ..Store::default() };
        store.connection.realtime = false;
        return;
    };
    let user_id = text(session, "userId");
    if store.me() != user_id {
        // Another account's friends and favourites must not show for a moment.
        store.roster = store.roster.emptied();
        store.favorites = Default::default();
    }
    store.session = Some(Session {
        revision,
        generation: number(session, "authScopeGeneration"),
        user_id,
        display_name: text(session, "displayName"),
        endpoint: text(session, "endpoint"),
        websocket: text(session, "websocket"),
        user: session.get("currentUserSnapshot").cloned().unwrap_or_default(),
        user_rev: super::next_user_rev(),
    });
}

/// The friend buckets of the user object. A patch replaces them only as a set:
/// a partial one would leave a friend in two of them.
pub(super) const BUCKETS: [&str; 4] = ["friends", "onlineFriends", "activeFriends", "offlineFriends"];

/// What VRChat said changed about the signed-in user, laid over what is known.
fn current_user(store: &mut Store, patch: &Value) {
    let Some(session) = store.session.as_mut() else { return };
    let Some(patch) = patch.as_object() else { return };
    let id = patch.get("id").and_then(Value::as_str).unwrap_or_default();
    if !id.is_empty() && id != session.user_id {
        return;
    }
    if !session.user.is_object() {
        session.user = Value::Object(Default::default());
    }
    let complete = BUCKETS.iter().all(|key| patch.get(*key).is_some_and(Value::is_array));
    let mut changed = false;
    if let Some(user) = session.user.as_object_mut() {
        for (key, value) in patch {
            if complete || !BUCKETS.contains(&key.as_str()) {
                user.insert(key.clone(), value.clone());
                changed = true;
            }
        }
    }
    if changed {
        session.user_rev = super::next_user_rev();
    }
    let name = text(&session.user, "displayName");
    if !name.is_empty() {
        session.display_name = name;
    }
}

fn phase(store: &mut Store, payload: &Value) {
    if text(payload, "userId") != store.me() {
        return;
    }
    let run_id = number(payload, "runId");
    step(&mut store.roster.load, payload.get("friends"));
    step(&mut store.favorites.load, payload.get("favorites"));
    store.connection.realtime = payload.pointer("/realtime/status").and_then(Value::as_str)
        == Some("ready")
        && payload.get("realtimeTransport").is_some_and(Value::is_object);
    store.connection.interrupted =
        payload.pointer("/realtimeHealth/interrupted").and_then(Value::as_bool) == Some(true);

    let baseline = (run_id, number(payload, "friendBaselineRevision"));
    let snapshot = payload.pointer("/friendBaseline/snapshot").filter(|v| v.is_object());
    if let Some(snapshot) = snapshot.filter(|_| baseline > store.roster.baseline) {
        let presence = snapshot.get("presenceById");
        let friends = snapshot
            .get("friendsById")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(id, record)| {
                let entry = presence.and_then(|presence| presence.get(id));
                (id.clone(), Friend::from_values(id, record, entry))
            })
            .collect();
        store.roster.replace(baseline, friends);
    }
    let snapshot = payload.pointer("/favoritesBaseline/snapshot").filter(|v| v.is_object());
    if let Some(snapshot) = snapshot.filter(|_| store.favorites.run_id != run_id) {
        let revision = store.favorites.revision + 1;
        store.favorites = Favorites { revision, ..Favorites::from_snapshot(snapshot, run_id) };
    }
}

/// A step only moves a list that has nothing to show yet: a retry in the
/// background must not blank friends that are already on screen.
fn step(load: &mut Load, step: Option<&Value>) {
    if *load == Load::Ready {
        return;
    }
    let Some(step) = step else { return };
    match step.get("status").and_then(Value::as_str) {
        Some("running") => *load = Load::Loading,
        Some("retryWaiting" | "failed") => {
            let error = text(step, "lastError");
            if !error.is_empty() {
                *load = Load::Failed(error);
            }
        }
        _ => {}
    }
}

fn friends(store: &mut Store, payload: &Value) {
    // `baselineRevision` counts the lists of one connection, not those of the run
    // `Roster::baseline` counts: the two cannot be compared.
    if !store.roster.hears(number(payload, "generation")) {
        return;
    }
    for patch in payload.get("patches").and_then(Value::as_array).into_iter().flatten() {
        let id = text(patch, "userId");
        let record = patch.get("record").cloned().unwrap_or_default();
        store.roster.patch(Friend::from_values(&id, &record, patch.get("presence")));
    }
    let mut removed = false;
    for id in payload.get("removals").and_then(Value::as_array).into_iter().flatten() {
        if let Some(id) = id.as_str() {
            if store.roster.friends.remove(id).is_some() {
                removed = true;
            }
        }
    }
    if removed {
        store.roster.touch();
    }
}

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn number(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or_default()
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

#[cfg(test)]
#[path = "reduce_tests.rs"]
mod tests;
