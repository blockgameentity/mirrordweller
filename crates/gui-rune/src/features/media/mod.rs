//! Screenshots: the folders VRChat writes, a day-by-day timeline, albums by
//! world and person, search, a viewer with the embedded details, favorites,
//! export, printing and sharing.

mod actions;
mod albums;
mod browse;
mod demo;
mod detail_load;
mod details;
mod grid;
mod load;
mod menu;
mod model;
mod pictures;
mod print;
mod rail;
mod delete;
mod bars;
mod toolbar;
mod share_options;
mod suggest;
mod print_caption;
mod print_view;
mod results;
mod search;
mod share;
mod share_manage;
mod share_messages;
mod share_view;
mod state;
mod viewer;
pub mod zoom;

use std::sync::Arc;

use rune::{El, Tx};
use rune_kit::Kit;
use vrcx_0_core::screenshots::ScreenshotFilter;

use super::Feature;
use crate::backend::events::Event;
use crate::state::{Route, State};

pub use demo::{demo, demo_viewer, picture};
pub use pictures::{Look, Pictures, counted};

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    library: state::Library,
    grid: state::Grid,
    search: state::Search,
    detail: state::Detail,
    pictures: Pictures,
    share: share::Share,
    print: print_view::Print,
    menu: Option<menu::Open>,
    zoom: zoom::Zoom,
    /// The viewer fills the window.
    full: bool,
    /// The page's width, to fold the folder rail away.
    width: f32,
    /// A picture to scroll back to when the grid returns.
    reveal: Option<String>,
}

pub static FEATURE: Feature = Feature {
    page,
    actions: page_actions,
    overlays,
    opened,
    on_event,
    ..Feature::named("media")
};

/// What another page wants to see on the screenshots page.
pub enum Open {
    /// One picture, by its path.
    Path(String),
    /// The pictures a filter finds.
    Filter(ScreenshotFilter),
}

/// Goes to the screenshots page and shows `what`.
pub fn open_screenshots(s: &mut State, what: Open, tx: &mut Tx) {
    crate::shell::go(s, Route::ScreenshotMetadata, tx);
    match what {
        Open::Path(path) => viewer::open(s, &path, tx),
        Open::Filter(filter) => {
            let search = &mut s.features.media.search;
            search.scope = model::Scope::from_filter(&filter);
            search.draft = rune::TextEdit::new(search.scope.text.clone());
            load::search(s);
        }
    }
}

/// Recomputes which pictures the page shows and how they sit in rows.
fn refresh(s: &mut State) {
    let media = &mut s.features.media;
    let results = !media.search.scope.is_empty();
    let library = &media.library;
    let mut shown = if results {
        media.search.found.as_ref().clone()
    } else if library.folder == model::FAVORITES {
        library.favorites.images.as_ref().clone()
    } else if library.folder == model::TIMELINE || !model::is_virtual(&library.folder) {
        library.images.as_ref().clone()
    } else {
        Vec::new()
    };
    if results {
        let search = &media.search;
        model::sort_results(&mut shown, &search.scope, search.sort, search.ascending);
    } else {
        model::sort_images(&mut shown, !library.oldest_first);
    }
    media.grid.shown = Arc::new(shown);
    let days = !results && media.library.folder == model::TIMELINE;
    let density = if results { state::Density::Standard } else { media.library.density };
    media.grid.relayout(density, days);
}

fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    (route == Route::ScreenshotMetadata).then(|| browse::page(s, k, layer))
}

fn page_actions(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Vec<El> {
    if route != Route::ScreenshotMetadata {
        return Vec::new();
    }
    browse::actions(s, k, layer)
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    share_view::overlays(s, k, layer);
    print_view::overlays(s, k, layer);
    menu::overlays(s, k, layer);
    viewer::fullscreen(s, k, layer);
}

/// Drops cached screenshot thumbnails and full-size images so memory returns when hidden.
pub fn release_pictures(s: &State) {
    s.features.media.pictures.clear();
}

fn opened(s: &mut State, route: Route, tx: &mut Tx) {
    if route == Route::ScreenshotMetadata {
        load::opened(s, tx);
        share::load_targets(s);
        print::load_options(s);
    } else {
        s.features.media.pictures.clear();
    }
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    match event.name.as_str() {
        "screenshotLibraryScanStatus" => {
            if let Some(status) = event.decode() {
                if s.features.media.library.prefs_loaded {
                    load::apply_scan(s, status, false);
                }
            }
        }
        "screenshotExportProgress" => {
            let progress: Option<vrcx_0_core::screenshots::ScreenshotExportProgress> =
                event.decode();
            if let Some(progress) = progress {
                s.features.media.library.export = progress.running.then_some(progress);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
