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

/// Whether this is the friends' side of the window: on a phone also while someone picked from
/// their list covers it, but not while something opened from a page covers that page.
pub(super) fn among_friends(s: &State) -> bool {
    if super::is_phone(s) { phone_list(s) } else { visible(s) }
}

/// Whether closing what is open leaves the friends list in its place, not only the page.
pub(super) fn friends_under(s: &State) -> bool {
    if super::is_phone(s) || s.window_sidebar_mode {
        return among_friends(s);
    }
    // In a wide window they stand beside each other, and a full page covers only the page.
    let in_place = !super::is_wide(s) && !super::full_page(s);
    in_place && (is_settings(s.visible_route()) || list_wanted(s))
}

/// Whether the panel's button would close it. On a phone it first leads back to the list from
/// what is open over it.
pub(super) fn closes(s: &State) -> bool {
    visible(s) && !(super::is_phone(s) && s.dialog.is_open())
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
        if s.dialog.is_open() {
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
    let open = closes(s);
    set(s, !open);
}
