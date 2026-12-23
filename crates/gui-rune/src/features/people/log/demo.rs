//! Made-up history for offline snapshots.

use super::model::Entry;
use super::refilter;
use crate::state::State;
use crate::store::Load;

/// Type, name, the name or rank before, and the new rank.
const HISTORY: &[(&str, &str, &str, &str)] = &[
    ("Friend", "Miru", "", ""),
    ("TrustLevel", "Kestrel", "Known User", "Trusted User"),
    ("DisplayName", "Oda", "Odalys", ""),
    ("Unfriend", "Rook", "", ""),
    ("FriendRequest", "Nim", "", ""),
    ("CancelFriendRequest", "Fenn", "", ""),
    ("Friend", "Tavi", "", ""),
    ("DisplayName", "Pilot with a really long display name", "Pilot", ""),
    ("TrustLevel", "Juno", "New User", "User"),
    ("Unfriend", "Marlow", "", ""),
    ("Friend", "Sable", "", ""),
    ("Friend", "Wren", "", ""),
];

pub fn demo(s: &mut State, owner: String) {
    let log = &mut s.features.people.log;
    log.owner = owner;
    log.load = Load::Ready;
    log.rows = HISTORY
        .iter()
        .enumerate()
        .map(|(at, (kind, name, before, after))| {
            let renamed = *kind == "DisplayName";
            Entry {
                row_id: (HISTORY.len() - at) as i64,
                created_at: format!("2026-12-{:02}T{:02}:15:00.000Z", 21 - at, 9 + at % 12),
                r#type: (*kind).to_owned(),
                user_id: format!("usr_00000000-0000-4000-8000-{at:012}"),
                display_name: (*name).to_owned(),
                previous_display_name: if renamed { (*before).to_owned() } else { String::new() },
                previous_trust_level: if renamed { String::new() } else { (*before).to_owned() },
                trust_level: (*after).to_owned(),
                friend_number: 0,
            }
        })
        .collect();
    refilter(s);
}
