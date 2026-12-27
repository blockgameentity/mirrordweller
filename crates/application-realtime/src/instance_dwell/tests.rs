mod arrivals;
mod remote_and_local;
mod rosters;

use super::*;
use vrcx_0_contracts::InstanceRosterMember;
use vrcx_0_core::friends::{
    FriendBaselineEntry, FriendBaselinePresence, FriendRecord, StateBucket,
};

fn roster(location: &str, members: &[(&str, i64)]) -> InstanceRosterSnapshot {
    InstanceRosterSnapshot {
        location: location.to_string(),
        world_name: String::new(),
        destination: String::new(),
        entered_at: String::new(),
        departed_user_ids: Vec::new(),
        replayed_departed_user_ids: Vec::new(),
        members: members
            .iter()
            .map(|(user_id, joined_at_ms)| InstanceRosterMember {
                user_id: (*user_id).to_string(),
                display_name: String::new(),
                joined_at_ms: Some(*joined_at_ms),
            })
            .collect(),
    }
}

fn place_from_record(entry: &FriendBaselineEntry, observed_ms: i64) -> FriendPlace {
    let record = &entry.presence;
    let parsed = parse_location(&record.location);
    if StateBucket::normalize(&record.state) != Some(StateBucket::Online)
        || !(parsed.is_traveling || parsed.is_real_instance)
    {
        return FriendPlace::Elsewhere {
            location: record.location.clone(),
        };
    }
    if parsed.is_traveling {
        return FriendPlace::Traveling {
            destination: record.traveling_to_location.clone(),
            since_ms: Some(observed_ms),
        };
    }
    FriendPlace::Present {
        location: record.location.clone(),
        since_ms: Some(observed_ms),
    }
}

fn places_from_records(
    records: &HashMap<String, FriendBaselineEntry>,
    observed_ms: i64,
) -> HashMap<String, FriendPlace> {
    records
        .iter()
        .map(|(user_id, record)| (user_id.clone(), place_from_record(record, observed_ms)))
        .collect()
}

fn friend(user_id: &str, state: &str, location: &str) -> FriendBaselineEntry {
    FriendBaselineEntry {
        record: FriendRecord {
            id: user_id.to_string(),
            ..FriendRecord::default()
        },
        presence: FriendBaselinePresence {
            state: state.into(),
            location: location.to_string(),
            ..FriendBaselinePresence::default()
        },
    }
}

fn entered_roster(
    location: &str,
    entered_at_ms: i64,
    members: &[(&str, i64)],
) -> InstanceRosterSnapshot {
    InstanceRosterSnapshot {
        entered_at: chrono::DateTime::from_timestamp_millis(entered_at_ms)
            .unwrap()
            .to_rfc3339(),
        ..roster(location, members)
    }
}
