//! The feed page: the toolbar above whichever view is chosen.

mod column_menu;
mod columns;
mod dates;
mod detail;
mod diff;
mod head;
mod list;
mod manager;
mod marks;
mod menus;
mod reorder;
mod sentence;
mod summary;
mod table;
mod toolbar;
mod welcome;

use rune::{El, col};
use rune_kit::Kit;

pub use manager::Draft;
pub use menus::MenuAt;

use super::control;
use super::prefs::View;
use crate::state::{Route, State};
use crate::ui;

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    if route != Route::Feed {
        return None;
    }
    if let Some(waiting) = ui::loading(k, &s.features.feed.load, control::open) {
        return Some(ui::page("feed", None, waiting));
    }
    let content = match s.features.feed.prefs.view {
        View::Sentences => list::build(s, k),
        View::Table => table::build(s, k),
        View::Columns => columns::build(s, k, layer),
    };
    let top = col()
        .key("feed-top")
        .w_full()
        .children(s.features.feed.welcome.then(|| welcome::build(s, k)))
        .children(toolbar::build(s, k, layer));
    let page = ui::page("feed", Some(top), content);
    if s.features.feed.prefs.view != View::Columns && crate::shell::page_width(s) > 1920.0 {
        return Some(
            col()
                .w_full()
                .h_full()
                .min_h(0.0)
                .items_center()
                .child(page.max_w(1800.0)),
        );
    }
    Some(page)
}

pub fn header_actions(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Vec<El> {
    if route != Route::Feed || s.features.feed.load != crate::store::Load::Ready {
        return Vec::new();
    }
    toolbar::header(s, k, layer)
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !crate::features::route_on_screen(s, Route::Feed) {
        return;
    }
    menus::overlay(s, k, layer);
    manager::overlay(s, k, layer);
    detail::preview_overlay(s, k, layer);
}

