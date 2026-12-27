use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use vrcx_0_contracts::InstanceRosterSnapshot;
use vrcx_0_core::location::parse_location;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FriendLocationTime {
    pub user_id: String,
    pub location: String,
    pub since_ms: Option<i64>,
    pub source: FriendLocationTimeSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FriendLocationTimeSource {
    GameLog,
    Realtime,
}

/// Where a friend is, and since when if their arrival was seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FriendPlace {
    Present {
        location: String,
        since_ms: Option<i64>,
    },
    Traveling {
        destination: String,
        since_ms: Option<i64>,
    },
    Elsewhere { location: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FriendLocationPhase {
    Inactive,
    Present,
    Traveling,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FriendLocationEntry {
    location: String,
    since_ms: Option<i64>,
    phase: FriendLocationPhase,
    local_conflict: bool,
}

#[derive(Debug, Default)]
struct LocalInstanceRoster {
    location: String,
    entered_at_ms: Option<i64>,
    arrival_starts: HashMap<String, i64>,
    joins: HashMap<String, LocalInstanceJoin>,
}

#[derive(Debug)]
struct LocalInstanceJoin {
    joined_at_ms: i64,
    since_ms: i64,
}

#[derive(Debug, Default)]
struct InstanceDwellState {
    friends: HashMap<String, FriendLocationEntry>,
    local_roster: LocalInstanceRoster,
    game_running: Option<bool>,
}

type RosterChangeCallback = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub struct InstanceDwellRegistry {
    state: Mutex<InstanceDwellState>,
    roster_change_callback: Mutex<Option<RosterChangeCallback>>,
}

impl fmt::Debug for InstanceDwellRegistry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InstanceDwellRegistry")
            .finish_non_exhaustive()
    }
}

fn normalized(value: &str) -> &str {
    value.trim()
}

fn observed_entry(place: &FriendPlace) -> FriendLocationEntry {
    let (location, since_ms, phase) = match place {
        FriendPlace::Present { location, since_ms } => (
            location.as_str(),
            *since_ms,
            FriendLocationPhase::Present,
        ),
        FriendPlace::Traveling {
            destination,
            since_ms,
        } => (
            destination.as_str(),
            since_ms.filter(|_| !destination.trim().is_empty()),
            FriendLocationPhase::Traveling,
        ),
        FriendPlace::Elsewhere { location } => {
            (location.as_str(), None, FriendLocationPhase::Inactive)
        }
    };
    FriendLocationEntry {
        location: normalized(location).to_string(),
        since_ms,
        phase,
        local_conflict: false,
    }
}

fn update_friend_entry(state: &mut InstanceDwellState, user_id: &str, place: &FriendPlace) {
    let mut next = observed_entry(place);
    next.local_conflict = state.local_roster.joins.contains_key(user_id)
        && state.local_roster.location != next.location;
    if let Some(previous) = state.friends.get(user_id) {
        if previous.location == next.location && previous.phase == next.phase {
            next.since_ms = previous.since_ms;
            next.local_conflict |= previous.local_conflict;
        }
    }
    if state.friends.get(user_id) != Some(&next) {
        state.local_roster.arrival_starts.remove(user_id);
    }
    state.friends.insert(user_id.to_string(), next);
}

fn update_local_roster(state: &mut InstanceDwellState, snapshot: &InstanceRosterSnapshot) {
    if state.game_running == Some(false) {
        state.local_roster = LocalInstanceRoster::default();
        return;
    }
    let mut previous = std::mem::take(&mut state.local_roster);
    let mut next = LocalInstanceRoster::default();
    if parse_location(&snapshot.location).is_real_instance {
        next.location = normalized(&snapshot.location).to_string();
        next.entered_at_ms = chrono::DateTime::parse_from_rfc3339(&snapshot.entered_at)
            .ok()
            .map(|time| time.timestamp_millis());
    }
    let same_visit =
        previous.location == next.location && previous.entered_at_ms == next.entered_at_ms;
    if same_visit {
        next.arrival_starts = std::mem::take(&mut previous.arrival_starts);
    } else if let Some(entered_at_ms) = next.entered_at_ms {
        next.arrival_starts = state
            .friends
            .iter()
            .filter_map(|(user_id, entry)| {
                let since_ms = entry.since_ms?;
                (entry.phase == FriendLocationPhase::Present
                    && !entry.local_conflict
                    && entry.location == next.location
                    && since_ms > 0
                    && since_ms <= entered_at_ms)
                    .then(|| (user_id.clone(), since_ms))
            })
            .collect();
    }
    if !snapshot.departed_user_ids.is_empty() {
        let observed_ms = chrono::Utc::now().timestamp_millis();
        for user_id in &snapshot.departed_user_ids {
            let user_id = normalized(user_id);
            if let Some(entry) = state.friends.get_mut(user_id) {
                entry.since_ms = entry.since_ms.map(|_| observed_ms);
            }
            next.arrival_starts.remove(user_id);
            previous.joins.remove(user_id);
        }
    }
    for user_id in &snapshot.replayed_departed_user_ids {
        next.arrival_starts.remove(normalized(user_id));
    }
    if !next.location.is_empty() {
        for member in &snapshot.members {
            let user_id = normalized(&member.user_id);
            let Some(joined_at_ms) = member.joined_at_ms.filter(|value| *value > 0) else {
                continue;
            };
            if user_id.is_empty() {
                continue;
            }
            if let Some(entry) = state.friends.get_mut(user_id) {
                entry.local_conflict |= entry.location != next.location;
            }
            let arrival_start = next
                .arrival_starts
                .remove(user_id)
                .filter(|since_ms| *since_ms <= joined_at_ms);
            let previous_join = previous.joins.get(user_id).filter(|_| same_visit);
            let since_ms = match previous_join {
                Some(join) if join.joined_at_ms == joined_at_ms => join.since_ms,
                Some(_) => joined_at_ms,
                None => arrival_start.unwrap_or(joined_at_ms),
            };
            next.joins.insert(
                user_id.to_string(),
                LocalInstanceJoin {
                    joined_at_ms,
                    since_ms,
                },
            );
        }
    }
    state.local_roster = next;
}

fn projected_friend(
    state: &InstanceDwellState,
    user_id: &str,
    entry: &FriendLocationEntry,
) -> FriendLocationTime {
    if let Some(join) = state.local_roster.joins.get(user_id) {
        return FriendLocationTime {
            user_id: user_id.to_string(),
            location: state.local_roster.location.clone(),
            since_ms: Some(join.since_ms),
            source: FriendLocationTimeSource::GameLog,
        };
    }

    FriendLocationTime {
        user_id: user_id.to_string(),
        location: entry.location.clone(),
        since_ms: entry.since_ms,
        source: FriendLocationTimeSource::Realtime,
    }
}

fn snapshot_locked(state: &InstanceDwellState) -> Vec<FriendLocationTime> {
    let mut snapshot = state
        .friends
        .iter()
        .map(|(user_id, entry)| projected_friend(state, user_id, entry))
        .collect::<Vec<_>>();
    snapshot.sort_by(|left, right| left.user_id.cmp(&right.user_id));
    snapshot
}

impl InstanceDwellRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_roster_change_callback(&self, callback: RosterChangeCallback) {
        let mut current = self
            .roster_change_callback
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *current = Some(callback);
    }

    pub fn sync_friends(
        &self,
        friends_by_id: &HashMap<String, FriendPlace>,
    ) -> Option<Vec<FriendLocationTime>> {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let previous = snapshot_locked(&state);
        state
            .friends
            .retain(|user_id, _entry| friends_by_id.contains_key(user_id));
        state
            .local_roster
            .arrival_starts
            .retain(|user_id, _| friends_by_id.contains_key(user_id));
        for (user_id, place) in friends_by_id {
            update_friend_entry(&mut state, user_id, place);
        }
        let next = snapshot_locked(&state);
        (next != previous).then_some(next)
    }

    pub fn observe_friend(
        &self,
        user_id: &str,
        place: &FriendPlace,
    ) -> Option<Vec<FriendLocationTime>> {
        let user_id = normalized(user_id);
        if user_id.is_empty() {
            return None;
        }
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let previous = state
            .friends
            .get(user_id)
            .map(|entry| projected_friend(&state, user_id, entry));
        update_friend_entry(&mut state, user_id, place);
        let next = state
            .friends
            .get(user_id)
            .map(|entry| projected_friend(&state, user_id, entry));
        (next != previous).then(|| snapshot_locked(&state))
    }

    pub fn observe_roster(&self, snapshot: &InstanceRosterSnapshot) {
        let changed = {
            let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
            let previous = snapshot_locked(&state);
            update_local_roster(&mut state, snapshot);
            snapshot_locked(&state) != previous
        };
        if !changed {
            return;
        }
        let callback = self
            .roster_change_callback
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        if let Some(callback) = callback {
            callback();
        }
    }

    pub fn snapshot(&self) -> Vec<FriendLocationTime> {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        snapshot_locked(&state)
    }

    pub fn forget_friend(&self, user_id: &str) -> Option<Vec<FriendLocationTime>> {
        let user_id = normalized(user_id);
        if user_id.is_empty() {
            return None;
        }
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let removed = state.friends.remove(user_id).is_some();
        state.local_roster.arrival_starts.remove(user_id);
        removed.then(|| snapshot_locked(&state))
    }

    #[cfg(test)]
    pub fn tracked_count(&self) -> (usize, usize) {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        (state.friends.len(), state.local_roster.joins.len())
    }

    pub fn clear(&self) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.friends.clear();
        state.local_roster = LocalInstanceRoster::default();
    }
}

impl vrcx_0_contracts::InstanceRosterObserver for InstanceDwellRegistry {
    fn on_instance_roster(&self, snapshot: InstanceRosterSnapshot) {
        self.observe_roster(&snapshot);
    }

    fn on_game_running(&self, running: bool) {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .game_running = Some(running);
        if !running {
            self.observe_roster(&InstanceRosterSnapshot::default());
        }
    }
}

#[cfg(test)]
mod tests;
