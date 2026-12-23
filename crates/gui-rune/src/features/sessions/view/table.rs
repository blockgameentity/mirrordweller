//! The table: a column per field, sortable, resizable and paged.

use rune::{El, GrowthSpec, ScrollSpec, col, el, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, Menu, Select};

use super::super::layout::{self, Col};
use super::super::{control, model, prefs};
use super::{cells, head};
use crate::state::State;
use crate::ui::table_layout::menu as columns_menu;
use crate::ui::icons;
use crate::i18n;

/// Gives a cell its column's width; the stretch column also takes the rest.
pub(super) fn sized(cell: El, s: &State, column: Col) -> El {
    let slice = &s.features.sessions;
    let width = slice.prefs.layout.width_in(column, slice.narrow());
    if slice.prefs.layout.stretch() == Some(column) {
        return cell.grow(1.0).w(width.unwrap_or_default()).min_w(0.0);
    }
    cell.w(width.unwrap_or_else(|| column.default_width())).min_w(0.0)
}

fn page_size(s: &State) -> usize {
    let prefs = &s.features.sessions.prefs;
    prefs::nearest(&prefs.page_sizes, prefs.layout.page_size.max(1)).max(1)
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let slice = &s.features.sessions;
    let size = page_size(s);
    let pages = slice.rows.len().div_ceil(size).max(1);
    let page = slice.table_page.min(pages - 1);
    let first = page * size;
    let count = slice.rows.len().saturating_sub(first).min(size);
    let height = if slice.prefs.compact_rows { 30.0 } else { 36.0 };
    let kit = k.clone();
    let rows = col()
        .key("sessions-table-rows")
        .w_full()
        .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            count,
            height,
            move |s: &State, index| {
                s.features.sessions.rows.get(first + index).map_or_else(String::new, model::row_key).into()
            },
            move |s: &State, index| {
                s.features.sessions.rows.get(first + index).map_or_else(el, |item| cells::line(s, &kit, item))
            },
        )
        .virtual_rows_version((slice.revision, s.store.closed.revision, crate::shell::shift_held(s)))
        .growth(GrowthSpec::default());
    col()
        .key("sessions-table")
        .focusable(true)
        .on_key(move |s: &mut State, event, _tx| {
            let to = match event.key {
                _ if event.mods != rune::Mods::default() => None,
                rune::Key::Left => page.checked_sub(1),
                rune::Key::Right => (page + 1 < pages).then_some(page + 1),
                _ => None,
            };
            if let Some(to) = to {
                control::turn_page(s, to);
            }
            to.is_some()
        })
        .on_layout(|s: &mut State, rect| {
            let slice = &mut s.features.sessions;
            let narrow = slice.narrow();
            slice.table_width = rect[2];
            if narrow != slice.narrow() {
                slice.revision += 1;
            }
        })
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(12.0)
        .child(head::build(s, k, &slice.prefs.layout))
        .child(
            col()
                .key(format!("sessions-table-scroll-{page}"))
                .w_full()
                .grow(1.0)
                .h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        )
        .child(footer(s, k, layer, page, pages, count))
}

fn turn(k: &Kit, key: &str, icon: &'static rune::Icon, label: &str, to: Option<usize>) -> El {
    let label = i18n::display(label);
    let button = IconButton::new(icon).label(label.clone()).help(label).disabled(to.is_none());
    match to {
        Some(page) => button.on_press(move |s: &mut State| control::turn_page(s, page)),
        None => button,
    }
    .build(k)
    .key(key.to_owned())
}

fn footer(s: &State, k: &Kit, layer: &mut Vec<El>, page: usize, pages: usize, shown: usize) -> El {
    let slice = &s.features.sessions;
    let total = slice.rows.len();
    let summary = i18n::plural("view.game_log.label.showing_summary", total)
        .replace("{shown}", &shown.to_string())
        .replace("<b>", "")
        .replace("</b>", "");
    let labels: Vec<String> = slice.prefs.page_sizes.iter().map(usize::to_string).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let current = page_size(s).to_string();
    let size = Select::new("sessions-page-size", &labels)
        .label(i18n::display("table.pagination.rows_per_page"))
        .width(80.0)
        .current(Some(current.as_str()))
        .open(s.ui.is_open("sessions-page-size"))
        .on_toggle(|s: &mut State| s.ui.toggle("sessions-page-size"))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(|s: &mut State, picked: &str, _tx| {
            s.ui.open = None;
            if let Ok(size) = picked.parse() {
                control::change_layout(s, |layout| layout.page_size = size);
                control::turn_page(s, 0);
            }
        })
        .build(k, layer);
    let back = page.checked_sub(1);
    let forward = (page + 1 < pages).then_some(page + 1);
    row()
        .key("sessions-table-foot")
        .w_full()
        .py(6.0)
        .gap(6.0)
        .items_center()
        .child(text(summary).font(k.ty.small).color(k.c.text_faint).truncate().grow(1.0).w(0.0))
        .child(size)
        .child(
            Button::new(i18n::t("ui.sessions.first_page", "First"))
                .variant(ButtonVariant::Ghost)
                .disabled(page == 0)
                .on_press(|s: &mut State| control::turn_page(s, 0))
                .build(k)
                .key("sessions-page-first"),
        )
        .child(turn(k, "sessions-page-previous", &icons::CHEVRON_LEFT, "table.pagination.previous", back))
        .child(text(format!("{}/{pages}", page + 1)).font(k.ty.small).color(k.c.text_muted))
        .child(turn(k, "sessions-page-next", &icons::CHEVRON_RIGHT, "table.pagination.next", forward))
        .child(
            Button::new(i18n::t("ui.sessions.last_page", "Last"))
                .variant(ButtonVariant::Ghost)
                .disabled(page + 1 >= pages)
                .on_press(move |s: &mut State| control::turn_page(s, pages - 1))
                .build(k)
                .key("sessions-page-last"),
        )
}

/// The column checklist, the lock and the reset.
pub fn options(s: &State, menu: Menu) -> Menu {
    columns_menu::options(layout::Menu, s, menu)
}

pub fn view_options(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let label = i18n::display("table.label.columns");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .label(label.clone())
        .help(label)
        .on_press(|s: &mut State| s.ui.toggle("sessions-options"))
        .build(k)
        .key("sessions-options-button");
    let menu = Menu::new("sessions-options")
        .trigger(trigger)
        .open(s.ui.is_open("sessions-options"))
        .on_close(|s: &mut State| s.ui.open = None);
    options(s, menu).build(k, layer)
}
