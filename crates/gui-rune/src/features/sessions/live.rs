//! New entries as they are recorded, and the clock of the current visit.

use std::time::Duration;

use rune::Tx;

use super::model::{self, HEAD_LIMIT};
use super::prefs::View;
use super::{control, query};
use crate::backend::events::Event;
use crate::state::{Route, State};
use crate::store::Load;

/// Entries often arrive in bursts, so they are read once a second at most.
const THROTTLE: Duration = Duration::from_millis(1000);

pub fn on_event(s: &mut State, event: &Event, tx: &mut Tx) {
    if !crate::features::route_on_screen(s, Route::GameLog) {
        return;
    }
    // The first route after signing in arrives without `opened`, and another
    // account may sign in while the page is up.
    match s.features.sessions.load {
        Load::Idle => control::open(s, tx),
        Load::Ready if s.features.sessions.owner != s.store.me() => control::reload(s),
        _ => {}
    }
    if s.features.sessions.load != Load::Ready {
        return;
    }
    let favorites_only = s.features.sessions.prefs.filter().favorites_only;
    if favorites_only && s.features.sessions.favorites_seen != s.store.favorites.revision {
        control::reload(s);
    }
    if event.name == "addGameLogEvent" && !s.features.sessions.live_pending {
        s.features.sessions.live_pending = true;
        s.backend.call(
            "game_log_live_throttle",
            |_host| async {
                tokio::time::sleep(THROTTLE).await;
                Ok::<_, String>(())
            },
            |s, _result, _tx| drain(s),
        );
    }
}

/// Reads what arrived, once nothing else is being read.
pub fn drain(s: &mut State) {
    let slice = &s.features.sessions;
    if !slice.live_pending || slice.live_running || slice.data == Load::Loading {
        return;
    }
    s.features.sessions.live_pending = false;
    if !crate::features::route_on_screen(s, Route::GameLog) {
        return;
    }
    let slice = &s.features.sessions;
    // Without a list to add to, or in the table, read the whole answer again.
    if slice.prefs.view == View::Table || slice.data != Load::Ready {
        control::reload(s);
        return;
    }
    let generation = slice.generation;
    let input = query::sessions_input(s, HEAD_LIMIT);
    s.features.sessions.live_running = true;
    s.backend.blocking(
        "app__game_log_sessions_query",
        move |host| {
            host.local_data().game_log_sessions_query(input).map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            s.features.sessions.live_running = false;
            if s.features.sessions.generation != generation {
                return drain(s);
            }
            match result {
                Ok(head) => {
                    let slice = &mut s.features.sessions;
                    let merged = model::merge_head(&slice.sessions, &head, slice.limit);
                    if merged != slice.sessions {
                        slice.sessions = merged;
                        slice.revision += 1;
                    }
                    super::names::resolve(s);
                    drain(s);
                }
                Err(_) => control::reload(s),
            }
        },
    );
}

/// Ticks twice a minute while the page is on screen.
pub fn start_clock(s: &mut State) {
    if s.features.sessions.ticking {
        return;
    }
    s.features.sessions.ticking = true;
    wait(s);
}

fn wait(s: &State) {
    s.backend.call_if(
        "game_log_clock",
        |host| async move {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                if host.app().is_visible() {
                    return Ok::<_, String>(());
                }
            }
        },
        |s, _result, _tx| {
            if crate::features::route_on_screen(s, Route::GameLog) {
                s.features.sessions.tick += 1;
                wait(s);
                true
            } else {
                s.features.sessions.ticking = false;
                false
            }
        },
    );
}
