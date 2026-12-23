//! What can be done with a column: dragging it, its menu and the view's options.

use rune::{El, col};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu, MenuItem};

use super::super::control;
use super::super::prefs;
use super::manager::Draft;
use super::reorder;
use crate::feedcolumns::Column;
use crate::state::State;
use crate::ui::icons;
use crate::i18n;

/// Between two columns.
pub const GAP: f32 = 10.0;

pub fn open_manager(s: &mut State, selected: Option<String>) {
    let columns = s.features.feed.prefs.columns.clone();
    s.features.feed.manager = Some(Draft::new(columns, selected));
    s.ui.open = None;
}

/// Puts the column at `from` where the one at `to` is.
fn move_column(s: &mut State, from: usize, to: usize) {
    // Only the order changes, so the loaded lists stay.
    if reorder::moved(&mut s.features.feed.prefs.columns, from, to) {
        prefs::save_columns(s);
    }
}

/// The handle a column is dragged by to another place.
pub fn grip(k: &Kit, id: &str, index: usize) -> El {
    col()
        .key(format!("feed-column-grip-{id}"))
        .w(14.0)
        .h(24.0)
        .center()
        .label(i18n::t("ui.feed.drag_column", "Drag to reorder"))
        .help(i18n::t("ui.feed.drag_column", "Drag to reorder"))
        .child(rune::icon(&icons::GRIP_VERTICAL, 12.0).color(k.c.icon_faint))
        .on_drag(move |s: &mut State, drag, _tx| {
            if drag.phase != rune::Phase::Up {
                return;
            }
            let widths: Vec<f32> =
                s.features.feed.prefs.columns.iter().map(|it| it.width as f32).collect();
            move_column(s, index, reorder::drop_index(&widths, GAP, index, drag.dx));
        })
}

pub fn pane_menu(s: &State, k: &Kit, layer: &mut Vec<El>, column: &Column, index: usize) -> El {
    let id = column.id.clone();
    let key = format!("feed-column-menu-{id}");
    let toggle = key.clone();
    let label = i18n::display("accessibility.more");
    let trigger = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .on_press(move |s: &mut State| s.ui.toggle(&toggle))
        .build(k)
        .key(format!("feed-column-more-{id}"));
    let count = s.features.feed.prefs.columns.len();
    let configured = id.clone();
    Menu::new(key.clone())
        .trigger(trigger)
        .open(s.ui.is_open(&key))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(
            MenuItem::new(i18n::display("view.feed.columns.manage"))
                .icon(&icons::SETTINGS)
                .on_select_tx(move |s: &mut State, _| open_manager(s, Some(configured.clone()))),
        )
        .item(
            MenuItem::new(i18n::display("table.action.move_column_left"))
                .icon(&icons::ARROW_LEFT)
                .disabled(index == 0)
                .on_select_tx(move |s: &mut State, _| {
                    s.ui.open = None;
                    move_column(s, index, index.saturating_sub(1));
                }),
        )
        .item(
            MenuItem::new(i18n::display("table.action.move_column_right"))
                .icon(&icons::ARROW_RIGHT)
                .disabled(index + 1 >= count)
                .on_select_tx(move |s: &mut State, _| {
                    s.ui.open = None;
                    move_column(s, index, index + 1);
                }),
        )
        .separator()
        .item(
            MenuItem::new(i18n::display("common.actions.delete"))
                .icon(&icons::TRASH2)
                .danger(true)
                .on_select_tx(move |s: &mut State, _| {
                    s.ui.open = None;
                    delete(s, &id);
                }),
        )
        .build(k, layer)
}

/// Removes a column; the last one can only give way to the presets.
fn delete(s: &mut State, id: &str) {
    let mut columns = s.features.feed.prefs.columns.clone();
    if columns.len() > 1 {
        columns.retain(|column| column.id != id);
        control::set_columns(s, columns);
    } else {
        s.ui.confirm = Some(crate::ui::Confirm::new(
            i18n::display("view.feed.columns.restore_preset_title"),
            i18n::display("view.feed.columns.restore_preset_description"),
            i18n::display("view.feed.columns.restore_preset_confirm"),
            |s, _| control::set_columns(s, crate::feedcolumns::default_config()),
        ));
    }
}

/// Density and the column manager.
pub fn options(s: &State, mut menu: Menu) -> Menu {
    let dense = s.features.feed.prefs.dense;
    menu = menu.group_label(i18n::display("view.feed.columns.density"));
    for (value, key) in crate::feedcolumns::DENSITY_OPTIONS {
        let chosen = value == "dense";
        menu = menu.item(MenuItem::new(i18n::display(key)).checked(chosen == dense).on_select_tx(
            move |s: &mut State, _| {
                s.ui.open = None;
                s.features.feed.prefs.dense = chosen;
                prefs::save_density(s);
            },
        ));
    }
    menu.separator().item(
        MenuItem::new(i18n::display("view.feed.columns.manage_list"))
            .icon(&icons::SETTINGS)
            .on_select_tx(|s: &mut State, _| open_manager(s, None)),
    )
}

