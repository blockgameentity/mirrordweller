//! Choosing what a panel shows.

use rune::{El, ScrollSpec, col, icon, row, text};
use rune_kit::{Dialog, Kit};

use super::{Address, names, storage};
use crate::dashboard::{Panel, WIDGETS, panel_value, resolve_panel_key, selectable_pages};
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::{self, measure};

const WIDTH: f32 = 640.0;

/// The least a tile can be and still hold its sentence on two lines.
const TILE: f32 = 260.0;

fn tile(k: &Kit, panel: &'static Panel, address: Address, on: bool) -> El {
    let name = names::name(panel);
    let words = col()
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .child(text(name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
        .children(names::about(panel).map(|about| {
            text(about).font(ui::small_print(k)).color(k.c.text_muted).wrap().w_full()
        }));
    ui::motion::press(row())
        .key(format!("dashboard-option-{}", panel.key))
        .role("button")
        .label(name)
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(10.0)
        .items_start()
        .radius(8.0)
        .border(1.0, if on { k.c.border_strong } else { k.c.border_muted })
        .fill(if on { k.c.surface_raised } else { rune::Color::TRANSPARENT })
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            s.features.dashboard.picker = None;
            if let Some(draft) = &mut s.features.dashboard.draft {
                draft.selected = Some(address);
            }
            let value = panel_value(Some(panel.key)).unwrap_or_default();
            storage::set_panel(s, address.0, address.1, value, tx);
        })
        .child(icon(names::glyph(panel), 16.0).color(k.c.icon_muted).mt(1.0))
        .child(words)
}

/// The panel selector.
pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let slice = &s.features.dashboard;
    let (Some(address), Some(board)) = (slice.picker, super::shown(s)) else { return };
    if s.route != Route::Dashboard {
        return;
    }
    let current = board.panel(address.0, address.1).and_then(|v| resolve_panel_key(Some(v)));
    let width = if measure::phone() { TILE } else { WIDTH - 32.0 };
    let group = |title: String, panels: Vec<&'static Panel>| {
        let tiles = panels
            .into_iter()
            .map(|panel| tile(k, panel, address, current.as_deref() == Some(panel.key)))
            .collect();
        col()
            .w_full()
            .gap(8.0)
            .child(text(title).font(k.ty.ui_medium).color(k.c.text_muted))
            .child(ui::flow::tiles(width, TILE, tiles))
    };
    let body = col()
        .key("dashboard-options")
        .w_full()
        .max_h(560.0)
        .px(16.0)
        .pt(2.0)
        .pb(16.0)
        .gap(16.0)
        .scroll(ScrollSpec::default())
        .child(group(i18n::t("ui.dashboard.widgets", "Widgets"), WIDGETS.iter().collect()))
        .child(group(i18n::t("ui.dashboard.pages", "Pages"), selectable_pages()));
    Dialog::new("dashboard-picker", i18n::display("view.dashboard.action.select_panel"))
        .open(true)
        .width(WIDTH)
        .fit()
        .child(body)
        .on_close(|s: &mut State| s.features.dashboard.picker = None)
        .build(k, layer);
}
