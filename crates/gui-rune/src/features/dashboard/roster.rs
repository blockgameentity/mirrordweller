//! The current instance and who is in it.

use vrcx_0_application_game::LogLocationSnapshot;

use super::data::{self, Line, Query};
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Player {
    pub user_id: String,
    pub name: String,
    pub joined_ms: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Room {
    pub location: String,
    pub world_name: String,
    pub group_name: String,
    pub created_at: String,
    pub count: i64,
    pub players: Vec<Player>,
}

/// What the game log knows of the instance, where the roster says nothing.
fn fill_from_log(room: &mut Room, log: Option<LogLocationSnapshot>) {
    let Some(log) = log.filter(|log| !log.location.is_empty() && log.location == room.location) else {
        return;
    };
    if room.created_at.is_empty() {
        room.created_at = log.created_at;
    }
    if room.world_name.is_empty() {
        room.world_name = log.world_name;
    }
}

pub(super) fn load(s: &mut State) {
    let Some(location) = crate::features::now::players::load::live_location(s) else {
        return data::finish(s, &Query::Players, Ok((Vec::new(), Room::default())));
    };
    let me = s.store.me().to_owned();
    s.backend.blocking(
        "app__player_list_current_snapshot",
        move |host| {
            let snapshot = host.current_player_list_snapshot(&location);
            let context = snapshot.context;
            let mut players: Vec<Player> = snapshot
                .players
                .into_iter()
                .map(|p| Player { user_id: p.user_id, name: p.display_name, joined_ms: p.joined_at_ms })
                .collect();
            if let Some(at) = players.iter().position(|p| p.user_id == me) {
                let own = players.remove(at);
                players.insert(0, own);
            }
            let mut room = Room {
                location,
                world_name: context.world_name,
                group_name: context.group_name,
                created_at: context.created_at,
                count: context.player_count.unwrap_or(0),
                players,
            };
            fill_from_log(&mut room, host.current_log_location_snapshot());
            Ok::<_, String>((Vec::<Line>::new(), room))
        },
        |s, result, _tx| data::finish(s, &Query::Players, result),
    );
}
