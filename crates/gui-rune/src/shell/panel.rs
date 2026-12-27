//! Whether the side panel shows.
//!
//! Three pages are wide enough that the friends list hides there unless asked
//! for, each remembering that on its own. Settings has no list at all. An open
//! profile follows the person around, except into Settings.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::{config, slice};
use crate::state::{Route, State};

const ROUTE_STATE: &str = "rightSidebarRouteOpenState";

thread_local! {
    static STORED_CACHE: RefCell<(String, BTreeMap<String, bool>)> =
        const { RefCell::new((String::new(), BTreeMap::new())) };
}

pub(super) fn is_settings(route: Route) -> bool {
    matches!(route, Route::Settings | Route::Themes)
}

/// The key of the current page when it hides the list by default.
fn hidden_path(s: &State) -> Option<&'static str> {
    match s.visible_route() {
        Route::FriendLocations => Some("/friends-locations"),
        Route::FriendList => Some("/social/friend-list"),
        Route::FavoriteFriends => Some("/favorites/friends"),
        Route::ChartsMutual => Some("/charts/mutual"),
        _ => None,
    }
}

fn with_stored<R>(s: &State, f: impl FnOnce(&BTreeMap<String, bool>) -> R) -> R {
    slice::read(s, |sh| {
        let raw = config::get(sh, ROUTE_STATE).unwrap_or("");
        STORED_CACHE.with(|cell| {
            let mut cache = cell.borrow_mut();
            if cache.0 != raw {
                cache.0.clear();
                cache.0.push_str(raw);
                cache.1 = if raw.is_empty() {
                    BTreeMap::new()
                } else {
                    serde_json::from_str(raw).unwrap_or_default()
                };
            }
            f(&cache.1)
        })
    })
}

fn stored(s: &State) -> BTreeMap<String, bool> {
    with_stored(s, Clone::clone)
}

pub(super) fn visible(s: &State) -> bool {
    if super::is_phone(s) {
        if s.dialog.is_open() && s.side_panel_open {
            return true;
        }
        return phone_list(s);
    }
    if is_settings(s.visible_route()) {
        return slice::read(s, |sh| sh.settings_dock);
    }
    list_wanted(s) || (s.side_panel_open && s.dialog.is_open())
}

/// Whether a phone shows the friends list, under whatever is open.
pub(super) fn phone_list(s: &State) -> bool {
    slice::read(s, |sh| sh.phone_dock)
}

/// Whether the friends list shows here with nothing else open.
pub(super) fn list_wanted(s: &State) -> bool {
    if is_settings(s.visible_route()) {
        return false;
    }
    match hidden_path(s) {
        Some(path) => with_stored(s, |map| map.get(path) == Some(&true)),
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
    if super::is_phone(s) {
        if !open && s.dialog.is_open() {
            super::close_detail(s);
        }
        slice::edit(s, |sh| sh.phone_dock = open);
        return;
    }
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
