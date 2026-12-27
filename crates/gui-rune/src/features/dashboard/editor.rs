//! Edit mode: rows to add and remove, panels to choose, and the settings of the
//! chosen one.

use rune::{El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, SegmentedControl};
use serde_json::Value;

use super::{Address, names, panel, storage, widget};
use crate::dashboard::{definition, resolve_panel_key};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const ROW: f32 = 280.0;

/// Below this width the settings go under the rows.
pub(super) const WIDE: f32 = 760.0;
/// The settings beside the rows, with the space around them.
pub(super) const SIDE: f32 = 272.0;

/// Changes the draft and loads what it then shows.
fn change(s: &mut State, tx: &mut rune::Tx, act: impl FnOnce(&mut storage::Draft)) {
    if let Some(draft) = &mut s.features.dashboard.draft {
        act(draft);
    }
    super::settle(s, tx);
}

fn add_row(s: &mut State, tx: &mut rune::Tx, at: usize) {
    change(s, tx, |draft| {
        draft.board.add_row(at, 1, false);
        draft.selected = Some((at, 0));
    });
    s.features.dashboard.picker = Some((at, 0));
}

/// A line between two rows that adds one there. The row itself says how it is split.
fn add_control(k: &Kit, at: usize) -> El {
    let label = i18n::t("ui.dashboard.add_row", "Add row");
    let line = || el().grow(1.0).h(1.0).fill(k.c.border_muted);
    row()
        .key(format!("dashboard-gap-{at}"))
        .w_full()
        .gap(6.0)
        .items_center()
        .child(line())
        .child(ui::icon_button(k, format!("dashboard-add-{at}"), &icons::PLUS, &label, false, move |s, tx| {
            add_row(s, tx, at);
        }))
        .child(line())
}

/// A dashboard without rows: what to do first.
fn first_row(k: &Kit) -> El {
    let add = Button::new(i18n::t("ui.dashboard.add_row", "Add row"))
        .icon(&icons::PLUS)
        .variant(ButtonVariant::Contrast)
        .on_press_tx(|s: &mut State, tx| add_row(s, tx, 0))
        .build(k)
        .key("dashboard-add-first");
    ui::empty(
        k,
        &icons::LAYOUT_DASHBOARD,
        &i18n::display("dashboard.empty"),
        &i18n::display("view.dashboard.action.add_a_row_to_start_building_this_dashboard"),
        Some(add),
    )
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
                i18n::display("view.dashboard.action.select_panel")
            } else {
                key.clone()
            }
        },
        names::name,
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
    let vertical = entry.vertical || super::room(s) < super::grid::BESIDE;
    let mut panels = Vec::new();
    for (index, value) in entry.panels.iter().enumerate() {
        let selected = draft.selected == Some((at, index));
        let drawn = canvas_panel(s, k, layer, value, (at, index), selected)
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0);
        panels.push(if vertical { drawn.w_full().h(0.0) } else { drawn.h_full().w(0.0) });
    }
    let body = if vertical { col() } else { row() };
    let height = if vertical && !entry.vertical { ROW * count as f32 } else { ROW };
    col()
        .key(format!("dashboard-editor-row-{at}"))
        .w_full()
        .px(8.0)
        .py(8.0)
        .gap(6.0)
        .child(head)
        .child(body.w_full().h(height).gap(8.0).items_stretch().children(panels))
}

/// The settings of the chosen panel, when one is chosen and shows something.
fn side(k: &Kit, draft: &storage::Draft) -> Option<El> {
    let address = draft.selected?;
    let value = draft.board.panel(address.0, address.1)?;
    let key = resolve_panel_key(Some(value)).filter(|key| !key.is_empty())?;
    let found = definition(Some(&key));
    let name = found.map_or_else(|| key.clone(), names::name);
    let about = found.and_then(names::about);
    let title = row()
        .gap(6.0)
        .items_center()
        .children(found.map(|found| icon(names::glyph(found), 14.0).color(k.c.icon_muted)))
        .child(text(name).font(k.ty.ui_medium).color(k.c.text_base));
    let pick = Button::new(i18n::display("view.dashboard.action.select_panel"))
        .variant(ButtonVariant::Neutral)
        .on_press(move |s: &mut State| s.features.dashboard.picker = Some(address))
        .build(k)
        .key("dashboard-pick");
    let clear = Button::new(i18n::display("common.actions.clear"))
        .variant(ButtonVariant::Neutral)
        .on_press_tx(move |s: &mut State, tx| {
            storage::set_panel(s, address.0, address.1, Value::Null, tx);
        })
        .build(k)
        .key("dashboard-clear");
    Some(
        col()
        .key("dashboard-side")
        .gap(10.0)
        .px(12.0)
        .py(12.0)
        .child(title)
        .children(about.map(|words| text(words).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full()))
        .child(row().gap(6.0).child(pick).child(clear))
        .children(
            found
                .filter(|found| found.category == "widget")
                .map(|_| widget::settings(k, value, address)),
        ))
}

pub fn editor(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let Some(draft) = &s.features.dashboard.draft else { return el() };
    if draft.board.rows.is_empty() {
        return first_row(k).key("dashboard-editor");
    }
    let mut rows = vec![add_control(k, 0)];
    for at in 0..draft.board.rows.len() {
        rows.push(editor_row(s, k, layer, draft, at));
        rows.push(add_control(k, at + 1));
    }
    let wide = super::room(s) >= WIDE;
    let canvas = col().gap(8.0).px(12.0).pb(12.0).children(rows);
    let side = side(k, draft).map(|side| side.border(1.0, k.c.border_muted).radius(8.0));
    let body = if wide {
        row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .items_stretch()
            .child(canvas.grow(1.0).w(0.0).h_full().scroll(ScrollSpec::default()).key("dashboard-canvas"))
            .children(side.map(|side| side.w(260.0).mr(12.0).mb(12.0).scroll(ScrollSpec::default())))
    } else {
        col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(canvas.w_full().grow(1.0).h(0.0).scroll(ScrollSpec::default()).key("dashboard-canvas"))
            .children(side.map(|side| side.mx(12.0).mb(12.0).max_h(240.0).scroll(ScrollSpec::default())))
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
