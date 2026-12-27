//! The times on this page count seconds, so it is drawn every second while it is seen.

use std::time::Duration;

use super::load;
use crate::features::route_on_screen;
use crate::state::{Route, State};

/// Starts counting, unless it does already.
pub fn start(s: &mut State) {
    if !std::mem::replace(&mut s.features.now.players.counting, true) {
        second(s);
    }
}

fn second(s: &mut State) {
    s.backend.call_if(
        "now_players_second",
        |host| async move {
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                if host.app().is_visible() {
                    return Ok::<_, String>(());
                }
            }
        },
        |s, _, _| {
            let on = route_on_screen(s, Route::PlayerList) && load::live_location(s).is_some();
            s.features.now.players.counting = on;
            if on {
                second(s);
            }
            on
        },
    );
}
