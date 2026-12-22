//! The feed page: the toolbar above whichever view is chosen.

mod columns;
mod dates;
mod detail;
mod diff;
mod head;
mod list;
mod manager;
mod menus;
mod sentence;
mod summary;
mod table;
mod toolbar;

use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

pub use dates::Calendar;
pub use manager::Draft;
pub use menus::MenuAt;

use super::control;
use super::prefs::{self, View};
use crate::state::{Route, State};
use crate::ui::icons;
use crate::{i18n, shell, ui};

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
        View::Table => table::build(s, k, layer),
        View::Columns => columns::build(s, k, layer),
    };
    let top = col()
        .key("feed-top")
        .w_full()
        .children(s.features.feed.welcome.then(|| welcome(k)))
        .children(toolbar::build(s, k, layer));
    Some(ui::page("feed", Some(top), content))
}

pub fn header_actions(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Vec<El> {
    if route != Route::Feed || s.features.feed.load != crate::store::Load::Ready {
        return Vec::new();
    }
    toolbar::header(s, k, layer)
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if s.visible_route() != Route::Feed {
        return;
    }
    menus::overlay(s, k, layer);
    manager::overlay(s, k, layer);
    detail::preview_overlay(s, k, layer);
}

/// Leads to the import pages in settings.
fn import(s: &mut State, tx: &mut Tx) {
    s.settings_tab = "advanced".to_owned();
    shell::go(s, Route::Settings, tx);
}

/// Shown once, to someone whose feed is still empty.
fn welcome(k: &Kit) -> El {
    col()
        .key("feed-welcome")
        .mx(20.0)
        .mb(12.0)
        .padding(12.0)
        .gap(6.0)
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .child(
            text(i18n::display("view.feed.first_run_tip.title"))
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(
            text(i18n::display("view.feed.first_run_tip.description"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .wrap(),
        )
        .child(
            row()
                .gap(8.0)
                .pt(4.0)
                .child(
                    Button::new(i18n::display(
                        "view.settings.advanced.advanced_ui.import_recovery.import_from_vrcx",
                    ))
                    .variant(ButtonVariant::Neutral)
                    .icon(&icons::DOWNLOAD)
                    .on_press_tx(import)
                    .build(k)
                    .key("feed-welcome-import"),
                )
                .child(
                    Button::new(i18n::display("view.feed.first_run_tip.dismiss"))
                        .variant(ButtonVariant::Ghost)
                        .on_press(|s: &mut State| {
                            s.features.feed.welcome = false;
                            s.features.feed.prefs.welcome_seen = true;
                            prefs::write(s, "onboarding_welcome_seen", "true".to_owned());
                        })
                        .build(k)
                        .key("feed-welcome-dismiss"),
                ),
        )
}
