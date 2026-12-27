//! People: every friend, how those friendships changed, and who is blocked or
//! muted.

pub(crate) mod colour;
mod dates;
mod demo;
pub(crate) mod grid_menu;
mod host;
pub(crate) mod list;
mod log;
mod moderation;
mod phone;
#[cfg(test)]
pub mod tests;

pub use demo::demo;
use rune::{El, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::state::{Route, State};
use crate::store::Load;

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    prefs: host::Prefs,
    list: list::State,
    log: log::State,
    moderation: moderation::State,
}

pub static FEATURE: Feature = Feature {
    page,
    actions,
    overlays,
    opened,
    on_event,
    ..Feature::named("people")
};

fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    match route {
        Route::FriendList => Some(list::page(s, k, layer)),
        Route::FriendLog => Some(log::page(s, k, layer)),
        Route::Moderation => Some(moderation::page(s, k, layer)),
        _ => None,
    }
}

fn actions(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Vec<El> {
    match route {
        Route::FriendList => list::actions(s, k, layer),
        Route::FriendLog => log::actions(s, k, layer),
        Route::Moderation => moderation::actions(s, k, layer),
        _ => Vec::new(),
    }
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    list::overlays(s, k, layer);
}

fn opened(s: &mut State, route: Route, tx: &mut Tx) {
    follow_account(s);
    // Also the side dock's "Try again".
    if matches!(s.store.roster.load, Load::Failed(_)) {
        host::reload_friends(s);
    }
    if route != Route::FriendLog {
        log::cancel_lookups(s);
    }
    // Leaving a table is the last chance to keep a column the user resized.
    match route {
        Route::FriendList => list::open(s),
        Route::FriendLog => log::open(s),
        Route::Moderation => moderation::open(s),
        _ => return,
    }
    host::load_prefs(s, tx);
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    follow_account(s);
    // A column resize reports nothing, so the next news from the runtime saves it.
    match event.name.as_str() {
        "realtimeFriendProjection" => {
            let log_changed = event.payload.get("friendLogChanged").and_then(|v| v.as_bool()) == Some(true);
            if log_changed {
                log::changed(s);
            }
            list::roster_changed(s);
        }
        "authenticatedRuntimePhase" => {
            if event.payload.pointer("/friendBaseline/friendLogChanged").and_then(|v| v.as_bool()) == Some(true) {
                log::changed(s);
            }
            list::roster_changed(s);
        }
        "friendProfileLoadStatus" => list::profile_load_status(s, &event.payload),
        "mutualGraphFetchStatus" => list::mutual_fetch_status(s, &event.payload),
        // The favourites filter has to follow the favourites.
        name if name.contains("avorite") => list::roster_changed(s),
        _ => {}
    }
}

/// Another account's rows must not survive the switch.
fn follow_account(s: &mut State) {
    let me = s.store.me().to_owned();
    if s.features.people.list.owner != me {
        s.features.people.list = list::State::for_account(me.clone(), &s.features.people.list);
    }
    if s.features.people.log.owner != me {
        s.features.people.log = log::State::for_account(me.clone(), &s.features.people.log);
    }
    if s.features.people.moderation.owner != me {
        s.features.people.moderation = moderation::State::for_account(me, &s.features.people.moderation);
    }
}

/// Closes the right-click menu of the friends list.
pub fn close_menu(s: &mut State) {
    s.features.people.list.menu = None;
}

/// A profile's mutual friends were just added to the stored graph: read the
/// counts again.
pub fn mutual_backfilled(s: &mut State) {
    if crate::features::route_on_screen(s, Route::FriendList) {
        list::reload_details(s);
    }
}
