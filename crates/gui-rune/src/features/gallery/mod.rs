//! The gallery (profile pictures, icons and prints) and the inventory.

mod actions;
mod bundles;
pub mod crop;
mod emoji;
mod emoji_view;
mod intake;
mod load;
mod menu;
mod model;
mod header;
mod page;
mod selection;
pub mod sprite;
mod state;
mod stock;
mod tiles;
mod viewer;
mod demo;
#[cfg(test)]
mod tests;

use rune::El;
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::state::{Route, State};

pub use bundles::unseen_bundles;
pub use demo::{demo, demo_crop, demo_plus};
pub use state::Slice;

pub static FEATURE: Feature = Feature {
    page: draw,
    actions,
    overlays,
    opened,
    on_event,
    ..Feature::named("gallery")
};

fn draw(s: &State, k: &Kit, _layer: &mut Vec<El>, route: Route) -> Option<El> {
    state::place(s, route).map(|place| page::page(s, k, place))
}

fn actions(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Vec<El> {
    state::place(s, route).map_or_else(Vec::new, |place| header::header(s, k, layer, place))
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !matches!(s.route, Route::Gallery | Route::Inventory) {
        return;
    }
    menu::overlays(s, k, layer);
    crop::upload_overlay(s, k, layer);
    stock::overlays(s, k, layer);
    viewer::overlays(s, k, layer);
}

fn opened(s: &mut State, route: Route, _tx: &mut rune::Tx) {
    if matches!(route, Route::Gallery | Route::Inventory) {
        s.features.gallery.clear_selection();
        s.features.gallery.menu = None;
    }
    match state::place(s, route) {
        Some(state::Place::Files(_)) => load::open_gallery(s),
        Some(place) => {
            bundles::mark_seen(s);
            load::open_inventory(s, place);
        }
        None => {}
    }
}

fn on_event(s: &mut State, event: &Event, tx: &mut rune::Tx) {
    bundles::follow(s);
    if event.name == "printsAutoCleanup" {
        if let Some(payload) = event.decode::<serde_json::Value>() {
            load::auto_cleanup(s, &payload, tx);
        }
    }
}
