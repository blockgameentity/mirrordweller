//! The table: a column per field, sortable and resizable.

use rune::{El, GrowthSpec, col, row, text};
use rune_kit::{IconButton, Kit, Menu};

use crate::ui::ScrollList as _;
use super::super::layout::{self, Col};
use super::super::model;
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

pub fn build(s: &State, k: &Kit) -> El {
    let slice = &s.features.sessions;
    // The rows, then the foot.
    let count = slice.rows.len() + 1;
    let height = if slice.prefs.compact_rows { 30.0 } else { 36.0 };
    let kit = k.clone();
    let rows = col()
        .key("sessions-table-rows")
        .w_full()
        .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            count,
            height,
            move |s: &State, index| {
                s.features.sessions.rows.get(index).map_or_else(|| "foot".to_owned(), model::row_key).into()
            },
            crate::ui::roomed(move |s: &State, index| {
                s.features.sessions.rows.get(index).map_or_else(|| foot(s, &kit), |item| cells::line(s, &kit, item))
            }),
        )
        .virtual_rows_version((crate::i18n::moment::style(), crate::ui::measure::room().map(f32::to_bits), slice.revision, s.store.closed.revision, crate::shell::shift_held(s)))
        .growth(GrowthSpec::default());
    col()
        .key("sessions-table")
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
                .key("sessions-table-scroll")
                .w_full()
                .grow(1.0)
                .h(0.0)
                .scroll_list("sessions-table-scroll")
                .child(rows),
        )
}

/// The last line: how many there are.
fn foot(s: &State, k: &Kit) -> El {
    let total = s.features.sessions.rows.len();
    let summary = i18n::plural("view.game_log.label.showing_summary", total)
        .replace("{shown}", &i18n::number(total))
        .replace("<b>", "")
        .replace("</b>", "");
    row().key("sessions-table-foot").w_full().center().py(10.0).child(text(summary).font(k.ty.small).color(k.c.text_faint))
}

/// The column checklist, the lock and the reset.
pub fn options(s: &State, menu: Menu) -> Menu {
    columns_menu::options(layout::Menu, s, menu)
}

pub fn view_options(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let label = i18n::display("table.label.columns");
    let trigger = IconButton::new(&icons::SLIDERS_HORIZONTAL)
        .variant(rune_kit::IconButtonVariant::GhostMuted)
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
