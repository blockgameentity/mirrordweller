//! Whether the friends panel shows. Three pages are wide enough that they hide
//! it unless it was asked for there, and each remembers that on its own.

use std::collections::BTreeMap;

use super::{config, slice};
use crate::state::{Route, State};

const ROUTE_STATE: &str = "rightSidebarRouteOpenState";

/// The key of the current page when it hides the panel by default.
fn hidden_path(s: &State) -> Option<&'static str> {
    match s.visible_route() {
        Route::FriendLocations => Some("/friends-locations"),
        Route::FriendList => Some("/social/friend-list"),
        Route::ChartsMutual => Some("/charts/mutual"),
        _ => None,
    }
}

fn stored(s: &State) -> BTreeMap<String, bool> {
    slice::read(s, |sh| {
        config::get(sh, ROUTE_STATE)
            .and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or_default()
    })
}

pub(super) fn visible(s: &State) -> bool {
    match hidden_path(s) {
        Some(path) => stored(s).get(path) == Some(&true),
        None => s.side_panel_open,
    }
}

pub(super) fn set(s: &mut State, open: bool) {
    let Some(path) = hidden_path(s) else {
        s.side_panel_open = open;
        return;
    };
    let mut routes = stored(s);
    routes.insert(path.to_owned(), open);
    if let Ok(raw) = serde_json::to_string(&routes) {
        config::set(s, ROUTE_STATE, raw);
    }
}

pub(super) fn toggle(s: &mut State) {
    let open = visible(s);
    set(s, !open);
}
