//! Edit mode: rows to add and remove, panels to choose, and the settings of the
//! chosen one.

use rune::{El, ScrollSpec, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Dialog, IconButton, IconButtonVariant, Kit, SegmentedControl};
use serde_json::Value;

use super::{Address, panel, storage, widget};
use crate::dashboard::{
    WIDGETS, definition, panel_value, resolve_panel_key, selectable_pages,
};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const ROW: f32 = 280.0;

/// Below this width the settings go under the rows.
const WIDE: f32 = 760.0;

/// Changes the draft and loads what it then shows.
fn change(s: &mut State, tx: &mut rune::Tx, act: impl FnOnce(&mut storage::Draft)) {
    if let Some(draft) = &mut s.features.dashboard.draft {
        act(draft);
    }
    super::settle(s, tx);
}

fn add_row(s: &mut State, tx: &mut rune::Tx, at: usize, panels: usize, vertical: bool) {
    change(s, tx, |draft| {
        draft.board.add_row(at, panels, vertical);
        draft.selected = Some((at, 0));
    });
    s.features.dashboard.picker = Some((at, 0));
}

fn add_control(k: &Kit, at: usize) -> El {
    let button = |key: &str, label: &str, panels: usize, vertical: bool| {
        Button::new(i18n::display(label))
            .variant(ButtonVariant::Outline)
            .on_press_tx(move |s: &mut State, tx| add_row(s, tx, at, panels, vertical))
            .build(k)
            .key(format!("dashboard-add-{key}-{at}"))
    };
    row()
        .w_full()
        
        .gap(6.0)
        .items_center()
        .flex_wrap()
        .child(text(i18n::display("view.dashboard.action.add_row")).font(k.ty.small).color(k.c.text_muted))
        .child(button("full", "dashboard.actions.add_full_row", 1, false))
        .child(button("split", "dashboard.actions.add_split_row", 2, false))
        .child(button("stacked", "dashboard.actions.add_vertical_row", 2, true))
}

fn canvas_panel(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    value: &Value,
    address: Address,
    selected: bool,
) -> El {
    let key = resolve_panel_key(Some(value)).unwrap_or_default();
    let label = definition(Some(&key)).map_or_else(
        || {
            if key.is_empty() {
                i18n::display("view.dashboard.label.not_configured")
            } else {
                key.clone()
            }
        },
        |found| i18n::display(found.label_key),
    );
    let empty = key.is_empty();
    // A cover over the live preview, so a press chooses the panel.
    let cover = el()
        .key(format!("dashboard-select-{}-{}", address.0, address.1))
        .role("button")
        .label(label)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radius(8.0)
        .border(if selected { 2.0 } else { 0.0 }, k.c.text_accent)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| {
            if let Some(draft) = &mut s.features.dashboard.draft {
                draft.selected = Some(address);
            }
            if empty {
                s.features.dashboard.picker = Some(address);
            }
        });
    el().child(panel::panel(s, k, layer, value, address).w_full().h_full()).child(cover)
}

fn editor_row(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &storage::Draft, at: usize) -> El {
    let entry = &draft.board.rows[at];
    let count = entry.panels.len();
    let layout = match (count, entry.vertical) {
        (1, _) => 0,
        (_, false) => 1,
        (_, true) => 2,
    };
    let labels = [
        i18n::t("ui.dashboard.layout_full", "Full"),
        i18n::t("ui.dashboard.layout_split", "Split"),
        i18n::t("ui.dashboard.layout_stacked", "Stacked"),
    ];
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let choose = SegmentedControl::new(&labels, Some(layout))
        .label(i18n::t("ui.dashboard.layout", "Row layout"))
        .fit()
        .on_pick(move |s: &mut State, picked, tx| {
            change(s, tx, |draft| {
                if picked == 0 {
                    draft.board.remove_panel(at, 1);
                    draft.selected = Some((at, 0));
                    return;
                }
                draft.board.set_panel(at, 1, draft.board.panel(at, 1).cloned().unwrap_or_default());
                if let Some(row) = draft.board.rows.get_mut(at) {
                    row.vertical = picked == 2;
                }
            });
        })
        .build(k)
        .key(format!("dashboard-layout-{at}"));
    let delete = IconButton::new(&icons::TRASH2)
        .variant(IconButtonVariant::GhostMuted)
        .label(format!("{} {} {}", i18n::display("common.actions.delete"), i18n::display("view.dashboard.label.row"), at + 1))
        .help(i18n::display("common.actions.delete"))
        .on_press_tx(move |s: &mut State, tx| {
            change(s, tx, |draft| {
                draft.board.remove_row(at);
                draft.selected = None;
            });
        })
        .build(k)
        .key(format!("dashboard-remove-row-{at}"));
    let head = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text(format!("{} {}", i18n::display("view.dashboard.label.row"), at + 1))
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(spacer())
        .child(choose)
        .child(delete);
    let mut panels = Vec::new();
    for (index, value) in entry.panels.iter().enumerate() {
        let selected = draft.selected == Some((at, index));
        let drawn = canvas_panel(s, k, layer, value, (at, index), selected)
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0);
        panels.push(if entry.vertical { drawn.w_full().h(0.0) } else { drawn.h_full().w(0.0) });
    }
    let body = if entry.vertical { col() } else { row() };
    col()
        .key(format!("dashboard-editor-row-{at}"))
        .w_full()
        
        .px(8.0).py(8.0)
        .child(head)
        .child(body.w_full().h(ROW).gap(8.0).items_stretch().children(panels))
}

fn side(k: &Kit, draft: &storage::Draft) -> El {
    let title = text(i18n::display("common.settings")).font(k.ty.ui_medium).color(k.c.text_base);
    let out = col().key("dashboard-side").gap(8.0).px(8.0).py(8.0).child(title);
    let chosen = draft.selected.and_then(|address| {
        draft.board.panel(address.0, address.1).map(|value| (address, value))
    });
    let Some((address, value)) = chosen else {
        return out.child(
            text(i18n::display("view.dashboard.success.panel_not_selected"))
                .font(k.ty.ui)
                .color(k.c.text_muted),
        );
    };
    let key = resolve_panel_key(Some(value)).unwrap_or_default();
    let found = definition(Some(&key));
    let name = found.map_or_else(
        || i18n::display("view.dashboard.label.not_configured"),
        |found| i18n::display(found.label_key),
    );
    let about = found.and_then(|found| found.description_key).map(i18n::display);
    let pick = Button::new(i18n::display("view.dashboard.action.select_panel"))
        .variant(ButtonVariant::Outline)
        .on_press(move |s: &mut State| s.features.dashboard.picker = Some(address))
        .build(k)
        .key("dashboard-pick");
    let clear = (!key.is_empty()).then(|| {
        Button::new(i18n::display("common.actions.clear"))
            .variant(ButtonVariant::Neutral)
            .on_press_tx(move |s: &mut State, tx| {
                storage::set_panel(s, address.0, address.1, Value::Null, tx);
            })
            .build(k)
            .key("dashboard-clear")
    });
    out.child(text(name).font(k.ty.ui).color(k.c.text_base))
        .children(about.map(|words| text(words).font(k.ty.small).color(k.c.text_muted).wrap().w_full()))
        .child(row().gap(6.0).child(pick).children(clear))
        .children(
            found
                .filter(|found| found.category == "widget")
                .map(|_| widget::settings(k, value, address)),
        )
}

pub fn editor(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let Some(draft) = &s.features.dashboard.draft else { return el() };
    let mut rows = vec![add_control(k, 0)];
    for at in 0..draft.board.rows.len() {
        rows.push(editor_row(s, k, layer, draft, at));
        rows.push(add_control(k, at + 1));
    }
    let area = s.features.dashboard.area[0];
    // Before anything is measured, take the common wide window.
    let wide = area == 0.0 || area >= WIDE;
    let canvas = col().gap(8.0).px(12.0).pb(12.0).children(rows);
    let side = side(k, draft).border(1.0, k.c.border_muted).radius(8.0);
    let body = if wide {
        row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .items_stretch()
            .child(canvas.grow(1.0).w(0.0).h_full().scroll(ScrollSpec::default()).key("dashboard-canvas"))
            .child(side.w(260.0).mr(12.0).mb(12.0).scroll(ScrollSpec::default()))
    } else {
        col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(canvas.w_full().grow(1.0).h(0.0).scroll(ScrollSpec::default()).key("dashboard-canvas"))
            .child(side.mx(12.0).mb(12.0).max_h(240.0).scroll(ScrollSpec::default()))
    };
    col()
        .key("dashboard-editor")
        .w_full()
        .h_full()
        .min_h(0.0)
        .on_layout_tx(|s: &mut State, rect, _tx| {
            let area = [rect[2], rect[3]];
            if s.features.dashboard.area != area {
                s.features.dashboard.area = area;
            }
        })
        .child(body)
}

/// The panel selector.
pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let slice = &s.features.dashboard;
    let (Some(address), Some(board)) = (slice.picker, super::shown(s)) else { return };
    if s.route != crate::state::Route::Dashboard {
        return;
    }
    let current = board.panel(address.0, address.1).and_then(|v| resolve_panel_key(Some(v)));
    let option = |id: &str, label: String, value: Value, on: bool| {
        ui::chip(k, &format!("dashboard-option-{id}"), &label, on, move |s: &mut State, tx| {
            s.features.dashboard.picker = None;
            if let Some(draft) = &mut s.features.dashboard.draft {
                draft.selected = Some(address);
            }
            storage::set_panel(s, address.0, address.1, value.clone(), tx);
        })
    };
    let group = |panels: Vec<&'static crate::dashboard::Panel>, template: &str| {
        let chips = panels.into_iter().map(|found| {
            let label = i18n::display_with(template, &[("value", &i18n::display(found.label_key))]);
            let value = panel_value(Some(found.key)).unwrap_or_default();
            option(found.key, label, value, current.as_deref() == Some(found.key))
        });
        row().w_full().gap(6.0).flex_wrap().children(chips)
    };
    let none = option(
        "none",
        i18n::display("view.dashboard.label.not_configured"),
        Value::Null,
        current.is_none(),
    );
    let unknown = current.as_deref().filter(|key| definition(Some(key)).is_none()).map(|key| {
        let label = i18n::display_with("view.dashboard.dynamic.existing_value", &[("value", key)]);
        option(key, label, board.panel(address.0, address.1).cloned().unwrap_or_default(), true)
    });
    let body = col()
        .key("dashboard-options")
        .w_full()
        .max_h(420.0)
        .px(16.0)
        .pb(16.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(row().gap(6.0).child(none).children(unknown))
        .child(group(WIDGETS.iter().collect(), "view.dashboard.dynamic.widget_value"))
        .child(group(selectable_pages(), "view.dashboard.dynamic.page_value"));
    Dialog::new("dashboard-picker", i18n::display("view.dashboard.action.select_panel"))
        .open(true)
        .width(520.0)
        .fit()
        .child(body)
        .on_close(|s: &mut State| s.features.dashboard.picker = None)
        .build(k, layer);
}
