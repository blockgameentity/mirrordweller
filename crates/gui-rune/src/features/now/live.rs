//! What the shared store does not keep: where I am, who is in my instance, when
//! friends got where they are, and the states between online and offline.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::location::is_real_instance;
use crate::state::State;

static NEXT_LIVE_REV: AtomicU64 = AtomicU64::new(1);

fn next_live_rev() -> u64 {
    NEXT_LIVE_REV.fetch_add(1, Ordering::Relaxed)
}

/// A friend's presence details the store drops.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Extra {
    pub pending_offline: bool,
    /// The place tag, kept while the store already calls the friend offline.
    pub place: String,
    pub traveling_to: String,
    pub online_since: Option<i64>,
}

impl Extra {
    pub fn from_view(view: &Value) -> Self {
        let tag = |pointer: &str| {
            view.pointer(pointer).and_then(Value::as_str).unwrap_or_default().to_owned()
        };
        Self {
            pending_offline: view.get("kind").and_then(Value::as_str) == Some("pendingOffline"),
            place: tag("/place/location/tag"),
            traveling_to: tag("/place/travelingTo/tag"),
            online_since: view.get("onlineSinceMs").and_then(Value::as_i64),
        }
    }
}

/// Someone the game log saw join my instance.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Observed {
    pub user_id: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Live {
    pub game_running: bool,
    pub location: String,
    pub destination: String,
    pub started_at: String,
    pub world_name: String,
    pub observed: Vec<Observed>,
    /// The last location in the log, for when the runtime has none yet.
    pub log_location: String,
    pub log_started_at: String,
    pub presence: HashMap<String, Extra>,
    /// The first times the runtime sent. It stamps everyone already somewhere
    /// with the moment it first looked, which is not when they got there.
    pub baseline: HashMap<String, (String, Option<i64>)>,
    /// User id to (location, since).
    pub times: HashMap<String, (String, Option<i64>)>,
    /// Globally unique revision bumped whenever live state changes.
    pub revision: u64,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            game_running: false,
            location: String::new(),
            destination: String::new(),
            started_at: String::new(),
            world_name: String::new(),
            observed: Vec::new(),
            log_location: String::new(),
            log_started_at: String::new(),
            presence: HashMap::new(),
            baseline: HashMap::new(),
            times: HashMap::new(),
            revision: next_live_rev(),
        }
    }
}

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

impl Live {
    pub fn touch(&mut self) {
        self.revision = next_live_rev();
    }

    /// Takes a `GameLogProjection`.
    pub fn game_log(&mut self, payload: &Value) {
        self.location = text(payload, "currentLocation");
        self.destination = text(payload, "currentDestination");
        self.started_at = text(payload, "currentLocationStartedAt");
        self.world_name = text(payload, "currentWorldName");
        self.observed = payload
            .get("currentLocationPlayers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|player| Observed {
                user_id: text(player, "userId"),
                name: text(player, "displayName"),
            })
            .collect();
        self.touch();
    }

    /// Takes the friend patches of a realtime projection or a baseline.
    pub fn friend_event(&mut self, name: &str, payload: &Value) {
        if name == "authenticatedRuntimePhase" {
            let by_id = payload
                .pointer("/friendBaseline/snapshot/presenceById")
                .and_then(Value::as_object);
            if let Some(by_id) = by_id {
                self.presence = by_id
                    .iter()
                    .filter_map(|(id, entry)| Some((id.clone(), Extra::from_view(entry.get("view")?))))
                    .collect();
                self.touch();
            }
            return;
        }
        let mut changed = false;
        for patch in payload.get("patches").and_then(Value::as_array).into_iter().flatten() {
            if let Some(view) = patch.pointer("/presence/view") {
                self.presence.insert(text(patch, "userId"), Extra::from_view(view));
                changed = true;
            }
        }
        for removed in payload.get("removals").and_then(Value::as_array).into_iter().flatten() {
            if let Some(id) = removed.as_str() {
                changed |= self.presence.remove(id).is_some();
                changed |= self.times.remove(id).is_some();
            }
        }
        if let Some(times) = payload.get("locationTimeSnapshot").and_then(Value::as_array) {
            changed = true;
            let first = self.baseline.is_empty();
            let mut next = HashMap::new();
            for time in times {
                let user = text(time, "userId");
                let entry = (text(time, "location"), time.get("sinceMs").and_then(Value::as_i64));
                if first {
                    self.baseline.insert(user.clone(), entry.clone());
                }
                // The game log saw them arrive, or they moved while we watched.
                let seen = text(time, "source") == "gameLog"
                    || self.baseline.get(&user) != Some(&entry);
                next.insert(user, (entry.0, entry.1.filter(|_| seen)));
            }
            self.times = next;
        }
        if changed {
            self.touch();
        }
    }
}

/// The signed-in user's own `location`, as VRChat last reported it.
fn profile_location(s: &State) -> String {
    let Some(session) = &s.store.session else {
        return String::new();
    };
    ["$locationTag", "location"]
        .into_iter()
        .map(|key| text(&session.user, key))
        .find(|value| !value.is_empty())
        .unwrap_or_default()
}

/// Where I am. While the game is closed this is only what VRChat says of me.
pub fn my_location(s: &State) -> String {
    let live = &s.features.now.live;
    if !live.game_running {
        return profile_location(s);
    }
    if live.location == "traveling" {
        return live.destination.clone();
    }
    [&live.location, &live.destination]
        .into_iter()
        .find(|value| !value.is_empty())
        .cloned()
        .or_else(|| Some(profile_location(s)).filter(|value| !value.is_empty()))
        .unwrap_or_else(|| live.log_location.clone())
}

/// The instance the player table is about, or what stands in its way.
pub fn roster_location(s: &State) -> String {
    let live = &s.features.now.live;
    if !live.location.is_empty() {
        return live.location.clone();
    }
    let profile = profile_location(s);
    if !profile.is_empty() && profile != "offline" {
        return profile;
    }
    if live.game_running && is_real_instance(&live.log_location) {
        return live.log_location.clone();
    }
    profile
}

/// The session's start time in the current instance.
pub fn roster_started_at(s: &State) -> &str {
    let live = &s.features.now.live;
    if live.started_at.is_empty() {
        &live.log_started_at
    } else {
        &live.started_at
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_start_is_known_only_if_the_friend_moved_or_the_log_saw_it() {
        let mut live = Live::default();
        let times = |a: (&str, i64), source: &str| {
            json!({ "locationTimeSnapshot": [
                { "userId": "usr_a", "location": a.0, "sinceMs": a.1, "source": source },
            ] })
        };
        let since = |live: &Live| live.times["usr_a"].1;
        live.friend_event("realtimeFriendProjection", &times(("wrld_a:1", 100), "realtime"));
        assert_eq!(since(&live), None);
        live.friend_event("realtimeFriendProjection", &times(("wrld_a:1", 100), "gameLog"));
        assert_eq!(since(&live), Some(100));
        live.friend_event("realtimeFriendProjection", &times(("wrld_b:2", 500), "realtime"));
        assert_eq!(since(&live), Some(500));
    }
}
