//! The page: the toolbar above the list of visits or the table.

mod blank;
mod cells;
mod dates;
mod events;
mod head;
mod list;
mod menus;
mod place;
mod table;
mod toolbar;
mod visit;

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, SegmentedControl};

#[cfg(test)]
pub use list::lines;
pub use menus::MenuAt;

use super::control;
use super::prefs::View;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::icons;
use crate::{i18n, ui};

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    if route != Route::GameLog {
        return None;
    }
    let slice = &s.features.sessions;
    if let Some(waiting) = ui::loading(k, &slice.load, control::open) {
        return Some(ui::page("sessions", None, waiting));
    }
    let content = match blank::build(s, k) {
        Some(blank) => blank,
        None => match slice.prefs.view {
            View::Sessions => list::build(s, k),
            View::Table => table::build(s, k),
        },
    };
    let has_rows = !slice.sessions.is_empty() || !slice.rows.is_empty();
    let top = col()
        .key("sessions-top")
        .w_full()
        .child(toolbar::build(s, k, layer))
        .children((slice.prefs.disabled && has_rows).then(|| disabled_note(k)));
    Some(ui::page("sessions", Some(top), content))
}

/// Said above old entries while nothing new is being saved.
fn disabled_note(k: &Kit) -> El {
    row()
        .key("sessions-disabled")
        .mx(20.0)
        .mb(8.0)
        .padding(10.0)
        .gap(8.0)
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .child(rune::icon(&icons::TRIANGLE_ALERT, 14.0).color(k.c.icon_base))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(2.0)
                .child(
                    text(i18n::display("view.game_log.label.game_log_is_disabled"))
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base),
                )
                .child(
                    text(i18n::display("view.game_log.action.enable_game_log_ingestion_in_settings_before_this_page_can_load_local_vrchat_activity"))
                        .font(crate::ui::small_print(k))
                        .color(k.c.text_muted)
                        .wrap(),
                ),
        )
}

/// Beside the page title: the view switch, reload and the view's options.
pub fn header_actions(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Vec<El> {
    let slice = &s.features.sessions;
    if route != Route::GameLog || slice.load != Load::Ready {
        return Vec::new();
    }
    let views = [View::Sessions, View::Table];
    let labels = [
        i18n::display("view.game_log.label.sessions"),
        i18n::display("view.game_log.label.table"),
    ];
    let selected = views.iter().position(|view| *view == slice.prefs.view);
    let switch = SegmentedControl::new(&labels, selected)
        .label(i18n::display("view.feed.toolbar.view_label"))
        .fit()
        .on_pick(move |s: &mut State, i, _tx| control::set_view(s, views[i]))
        .build(k)
        .key("sessions-view");
    let refresh = i18n::display("common.actions.refresh");
    let phone = crate::shell::is_phone(s);
    let mut out = Vec::new();
    if !phone || slice.prefs.view == View::Table {
        out.push(switch);
    }
    out.push(
        IconButton::new(&icons::REFRESH_CW)
            .variant(rune_kit::IconButtonVariant::GhostMuted)
            .label(refresh.clone())
            .help(refresh)
            .on_press(control::reload)
            .build(k)
            .key("sessions-refresh"),
    );
    match slice.prefs.view {
        View::Sessions if !slice.sessions.is_empty() => {
            let open = control::all_open(s);
            let label = i18n::display(if open {
                "view.game_log.sessions.collapse_all"
            } else {
                "view.game_log.sessions.expand_all"
            });
            let press = move |s: &mut State| control::expand_all(s, !open);
            let button = if phone {
                IconButton::new(if open { &icons::CHEVRONS_DOWN_UP } else { &icons::CHEVRONS_UP_DOWN })
                    .variant(rune_kit::IconButtonVariant::GhostMuted)
                    .label(label.clone())
                    .help(label)
                    .on_press(press)
                    .build(k)
            } else {
                Button::new(label).variant(ButtonVariant::Neutral).on_press(press).build(k)
            };
            out.push(button.key("sessions-expand-all"));
        }
        View::Sessions => {}
        View::Table => out.push(table::view_options(s, k, layer)),
    }
    out
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if crate::features::route_on_screen(s, Route::GameLog) {
        menus::overlay(s, k, layer);
    }
}

/// A counted phrase of the sessions view.
pub fn count(name: &str, n: usize) -> String {
    i18n::plural(&format!("ui.sessions.{name}"), n)
}
