//! The tools section: the catalog of tools, the chatbox, the VRChat log viewer
//! and importing favourites.

mod catalog;
mod chatbox;
mod common;
mod import;
mod log;

use rune::{El, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::state::{Route, State};

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    catalog: catalog::Catalog,
    chatbox: chatbox::Chatbox,
    log: log::Log,
    import: import::Import,
}

pub static FEATURE: Feature = Feature {
    page,
    actions,
    opened,
    on_event,
    overlays: chatbox::overlays,
    ..Feature::named("tools")
};

fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    match route {
        Route::Tools => Some(catalog::view::page(s, k, layer)),
        Route::VrchatLog => Some(log::view::page(s, k, layer)),
        Route::Chatbox => Some(chatbox::view::page(s, k, layer)),
        Route::FavoriteImport => Some(import::view::page(s, k, layer)),
        _ => None,
    }
}

fn actions(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Vec<El> {
    match route {
        Route::VrchatLog => log::view::actions(s, k),
        Route::Chatbox => chatbox::view::actions(s, k, layer),
        _ => Vec::new(),
    }
}

fn opened(s: &mut State, route: Route, _tx: &mut Tx) {
    chatbox::visible(s, route == Route::Chatbox);
    import::visible(s, route == Route::FavoriteImport);
    log::visible(s, route == Route::VrchatLog);
    if route == Route::Tools {
        catalog::load(s);
    }
}

fn on_event(s: &mut State, event: &Event, tx: &mut Tx) {
    catalog::on_event(s, event);
    chatbox::on_event(s, event, tx);
    import::on_event(s, event, tx);
}

/// The dictionary key that says what the chatbox is doing, from its status.
#[must_use]
pub fn chatbox_status_key(status: &serde_json::Value) -> Option<&'static str> {
    <chatbox::model::Status as serde::Deserialize>::deserialize(status)
        .ok()
        .map(|status| status.label_key())
}

/// Re-reads the tools page summaries, after a tool dialog saved something.
pub fn refresh_status(s: &mut State) {
    catalog::refresh(s);
}

/// Opens FavoriteImport for friends, worlds or avatars.
pub fn import_favorites(s: &mut State, kind: crate::favorites::Kind, tx: &mut Tx) {
    import::open(s, kind, tx);
}

/// Made-up rows for looking at the pages offline.
pub fn demo(s: &mut State) {
    catalog::demo(s);
    log::demo(s);
    chatbox::demo(s);
    import::demo(s);
}
