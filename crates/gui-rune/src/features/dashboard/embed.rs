//! Other features' pages, inside a panel.
//!
//! A page is a pure function of the state, so drawing one is just asking its
//! feature. Loading is not: features load when their route opens, so each
//! embedded route is announced to them as if it had been opened.

use rune::{El, Tx, col};
use rune_kit::Kit;

use crate::dashboard::{normalize_panel_key, page_panel, resolve_panel_key};
use crate::features::FEATURES;
use crate::state::{Route, State};

/// The page a panel embeds.
#[must_use]
pub fn route_of(key: &str) -> Option<Route> {
    page_panel(Some(&normalize_panel_key(Some(key))))
}

/// The pages the dashboard on screen embeds.
pub fn shown_routes(s: &State) -> Vec<Route> {
    let mut routes = Vec::new();
    if let Some(board) = super::shown(s) {
        for panel in board.rows.iter().flat_map(|row| row.panels.iter()) {
            let route = resolve_panel_key(Some(panel)).and_then(|key| route_of(&key));
            if let Some(route) = route.filter(|route| !routes.contains(route)) {
                routes.push(route);
            }
        }
    }
    routes
}

/// Tells every feature that `route` opened.
fn announce(s: &mut State, route: Route, tx: &mut Tx) {
    for feature in FEATURES {
        (feature.opened)(s, route, tx);
    }
}
/// Loads every embedded page.
pub fn open(s: &mut State, tx: &mut Tx) {
    if s.route != Route::Dashboard || !s.signed_in {
        return;
    }
    for route in shown_routes(s) {
        announce(s, route, tx);
    }
}

/// The page itself.
pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> El {
    FEATURES
        .iter()
        .find_map(|feature| (feature.page)(s, k, layer, route))
        .unwrap_or_else(col)
}
