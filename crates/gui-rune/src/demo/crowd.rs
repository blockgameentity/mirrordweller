//! A roster the size of a busy account's, to measure what a redraw costs.

use serde_json::json;

use crate::features::now::info::{Lookup, World};
use crate::state::State;
use crate::store::{Friend, Place, Presence};

const FRIENDS: usize = 600;
const WORLDS: usize = 40;
const STATUS: [&str; 4] = ["active", "join me", "ask me", "busy"];

/// Every fourth friend in a world others are in too, some private, most offline.
fn presence(at: usize) -> Presence {
    match at % 8 {
        0 | 1 => Presence::InGame(Place::Instance(format!(
            "wrld_{:04}:{}~group(grp_{})~groupAccessType(plus)~region(eu)",
            at % WORLDS,
            at % WORLDS,
            at % 7,
        ))),
        2 => Presence::InGame(Place::Private),
        3 => Presence::Website,
        _ => Presence::Offline,
    }
}

/// Puts the crowd in the place of the few made-up friends.
pub fn fill(s: &mut State) {
    let friend = |at: usize| {
        let record = json!({
            "id": format!("usr_{at:04}"), "displayName": format!("Friend number {at}"),
            "status": STATUS[at % 4],
            "statusDescription": "out looking for quiet worlds",
            "bio": "Likes music, long walks and building things. ".repeat(8),
            "bioLinks": ["https://example.invalid/a", "https://example.invalid/b"],
            "tags": (0..14).map(|tag| format!("system_trust_tag_{tag}")).collect::<Vec<_>>(),
            "last_login": "2026-12-01T10:00:00Z", "last_activity": "2026-12-02T10:00:00Z",
            "date_joined": "2020-01-01", "developerType": "none", "lastPlatform": "standalonewindows",
        });
        let mut friend = Friend::from_values(&format!("usr_{at:04}"), &record, None);
        friend.presence = presence(at);
        friend
    };
    s.store.roster.friends =
        (0..FRIENDS).map(friend).map(|friend| (friend.id.clone(), friend)).collect();
    s.store.roster.touch();
    let ids: Vec<String> = s.store.roster.friends.keys().cloned().collect();
    if let Some(session) = s.store.session.as_mut() {
        session.user = json!({
            "id": session.user_id, "displayName": "You", "friends": ids, "offlineFriends": ids,
        });
    }
    for at in 0..WORLDS {
        let world = World { name: format!("World number {at}"), capacity: 40, ..World::default() };
        s.features.now.info.worlds.insert(format!("wrld_{at:04}"), Lookup::Ready(world));
    }
    s.features.now.info.touch();
}
