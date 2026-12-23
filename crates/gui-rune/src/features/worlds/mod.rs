//! Worlds: places you have been ("Visited"), the VRChat search ("Discover")
//! and what you looked at lately ("Recently viewed").

mod dates;
mod demo;
mod discover;
mod recent;
mod util;
pub(crate) mod visit;
mod visited;

use rune::{El, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::state::{Route, State};

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    recent: recent::Recent,
    visited: visited::Visited,
    discover: discover::Discover,
    prefs: util::Prefs,
    room: visit::actions::Room,
    /// The account the three pages were filled for.
    account: String,
}

pub use demo::{demo_day, demo_visit, fill as demo};
pub use visited::link::{Link, show_visit};
pub use recent::noticed as history_recorded;

pub static FEATURE: Feature = Feature {
    page,
    actions,
    overlays,
    opened,
    on_event,
    ..Feature::named("worlds")
};

/// The words in Discover's search box.
#[cfg(test)]
pub(crate) fn discover_text(s: &State) -> &str {
    &s.features.worlds.discover.text.text
}

fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    match route {
        Route::BrowseHistory => Some(recent::page(s, k, layer)),
        Route::InstanceHistory => Some(visited::view::page(s, k, layer)),
        Route::Search => Some(discover::view::page(s, k, layer)),
        _ => None,
    }
}

fn actions(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Vec<El> {
    match route {
        Route::BrowseHistory => recent::actions(s, k, layer),
        Route::InstanceHistory => visited::view::actions(s, k),
        Route::Search => discover::view::actions(s, k, layer),
        _ => Vec::new(),
    }
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    discover::providers::dialog(s, k, layer);
    visit::dialogs::overlay(s, k, layer);
}

fn opened(s: &mut State, route: Route, tx: &mut Tx) {
    if !matches!(route, Route::BrowseHistory | Route::InstanceHistory | Route::Search) {
        return;
    }
    for_account(s);
    util::load_prefs(s);
    match route {
        Route::BrowseHistory => recent::load(s),
        Route::InstanceHistory => visited::host::open(s),
        Route::Search => discover::host::open(s, tx),
        _ => {}
    }
}

/// Another account's history must not survive a switch.
fn for_account(s: &mut State) {
    let me = s.store.me().to_owned();
    if s.features.worlds.account != me {
        s.features.worlds = Slice { account: me, ..Slice::default() };
    }
}

fn on_event(s: &mut State, _event: &Event, tx: &mut Tx) {
    // Signing in while one of these pages is already showing fills it.
    let route = s.visible_route();
    if !s.store.me().is_empty() && s.features.worlds.account != s.store.me() {
        opened(s, route, tx);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod delete_tests;
