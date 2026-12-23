//! Whether the side panel shows.
//!
//! Three pages are wide enough that the friends list hides there unless asked
//! for, each remembering that on its own. Settings has no list at all. An open
//! profile follows the person around, except into Settings.

use std::collections::BTreeMap;

use super::{config, slice};
use crate::state::{Route, State};

const ROUTE_STATE: &str = "rightSidebarRouteOpenState";

pub(super) fn is_settings(route: Route) -> bool {
    matches!(route, Route::Settings | Route::Themes)
}

/// The key of the current page when it hides the list by default.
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
    if is_settings(s.visible_route()) {
        return slice::read(s, |sh| sh.settings_dock);
    }
    list_wanted(s) || (s.side_panel_open && s.dialog.is_open())
}

/// Whether the friends list shows here with nothing else open.
pub(super) fn list_wanted(s: &State) -> bool {
    if is_settings(s.visible_route()) {
        return false;
    }
    match hidden_path(s) {
        Some(path) => stored(s).get(path) == Some(&true),
        None => s.side_panel_open,
    }
}

/// Something was opened to be looked at.
pub(super) fn show_entity(s: &mut State) {
    s.side_panel_open = true;
    if is_settings(s.visible_route()) {
        slice::edit(s, |sh| sh.settings_dock = true);
    }
}

fn set(s: &mut State, open: bool) {
    if is_settings(s.visible_route()) {
        slice::edit(s, |sh| sh.settings_dock = open);
        return;
    }
    let Some(path) = hidden_path(s) else {
        s.side_panel_open = open;
        return;
    };
    // An open profile would keep the panel up, so closing closes it for real.
    if !open && s.dialog.is_open() {
        s.side_panel_open = false;
    }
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
