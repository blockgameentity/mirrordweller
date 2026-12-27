//! Now: friends by place (FriendLocations) and my instance (PlayerList).

mod arrivals;
pub(crate) mod decorations;
pub(crate) mod groups;
pub(crate) mod info;
mod join;
pub(crate) mod labels;
mod live;
pub(crate) mod motion;
mod parts;
pub(crate) mod places;
pub mod players;
mod prefs;

use rune::{El, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::location::is_real_instance;
use crate::state::{Route, State};

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The account everything below belongs to.
    pub owner: String,
    pub info: info::Info,
    pub arrivals: arrivals::Arrivals,
    pub decorations: decorations::Decorations,
    pub live: live::Live,
    pub prefs: prefs::Prefs,
    pub places: places::State,
    pub players: players::State,
}

pub static FEATURE: Feature = Feature { page, opened, on_event, ..Feature::named("now") };

/// Whether the game's log has them in the instance I am in.
pub(crate) fn with_me(s: &State, user_id: &str) -> bool {
    let live = &s.features.now.live;
    live.game_running && !user_id.is_empty() && live.observed.iter().any(|seen| seen.user_id == user_id)
}

fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    match route {
        Route::FriendLocations => Some(places::view::page(s, k, layer)),
        Route::PlayerList => Some(players::view::page(s, k, layer)),
        _ => None,
    }
}

fn opened(s: &mut State, route: Route, _tx: &mut Tx) {
    if !matches!(route, Route::FriendLocations | Route::PlayerList) {
        return;
    }
    let me = s.store.me().to_owned();
    if s.features.now.owner != me {
        // Another account's instance, moderations and visits are not mine.
        let old = std::mem::take(&mut s.features.now);
        s.features.now.live = old.live;
        s.features.now.info.worlds = old.info.worlds;
        s.features.now.owner = me;
    }
    s.features.now.live.game_running = s.store.connection.game_running;
    s.features.now.places.menu = None;
    s.features.now.players.layout.header_menu = None;
    prefs::load(s);
    info::load_visited(s);
    seed_location(s);
    if route == Route::PlayerList {
        players::load::storage(s);
        players::load::all(s);
    }
}

/// Events only tell of changes, so ask the host where the game already is.
fn seed_location(s: &mut State) {
    s.backend.blocking(
        "app__player_list_current_snapshot",
        |host| {
            let snapshot = host.current_player_list_snapshot("");
            let log = host.current_log_location_snapshot();
            Ok::<_, String>((snapshot, log))
        },
        |s, result, tx| {
            let Ok((snapshot, log)) = result else { return };
            let live = &mut s.features.now.live;
            let mut changed = false;
            if live.location.is_empty() {
                live.location = snapshot.context.location.clone();
                live.world_name = snapshot.context.world_name.clone();
                live.started_at = snapshot.context.created_at.clone();
                live.observed = snapshot
                    .players
                    .iter()
                    .map(|player| live::Observed {
                        user_id: player.user_id.clone(),
                        name: player.display_name.clone(),
                    })
                    .collect();
                changed = true;
            }
            if let Some(log) = log {
                if is_real_instance(&log.location) {
                    live.log_location = log.location;
                    live.log_started_at = log.created_at;
                    changed = true;
                }
            }
            if changed {
                live.touch();
            }
            refresh(s, tx);
        },
    );
}

/// Asks for whatever the page on screen is missing.
pub fn refresh(s: &mut State, _tx: &mut Tx) {
    if crate::features::route_on_screen(s, Route::FriendLocations) {
        places::wanted(s);
    }
    if crate::features::route_on_screen(s, Route::PlayerList) {
        players::load::roster(s);
    }
}

fn on_event(s: &mut State, event: &Event, tx: &mut Tx) {
    match event.name.as_str() {
        "updateIsGameRunning" => {
            let running = s.store.connection.game_running;
            s.features.now.live.game_running = running;
            refresh(s, tx);
        }
        "gameLogProjection" => {
            let before = s.features.now.live.location.clone();
            s.features.now.live.game_log(&event.payload);
            if before != s.features.now.live.location {
                players::left_instance(s);
                info::load_visited(s);
            }
            refresh(s, tx);
        }
        "realtimeFriendProjection" | "authenticatedRuntimePhase" => {
            s.features.now.live.friend_event(&event.payload);
            arrivals::load(s);
            if crate::features::route_on_screen(s, Route::FriendLocations) {
                places::wanted(s);
            }
        }
        "realtimeFeedProjection" => decorations::feed(s, &event.payload),
        "mutualGraphFetchStatus" => {
            players::load::graph_status(s, &event.payload);
        }
        _ => {}
    }
}

/// Only the group instances, for the offline scenes.
pub fn demo_groups(s: &mut State) {
    s.features.now.places.segment = places::model::Segment::Groups;
}
