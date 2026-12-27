//! View mode: rows that share the height, each of one or two panels, with
//! lines between them to drag.

use rune::{Cursor, El, Phase, ScrollSpec, col, el, row};
use rune_kit::{Button, ButtonVariant, Kit};

use super::model::{Board, MIN_PANEL};
use super::{panel, storage};
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

const LINE: f32 = 8.0;
/// Percent one arrow press moves a line.
const STEP: f32 = 2.0;
const MIN_HEIGHT: f32 = 180.0;
/// Below this width the two panels of a row stand one over the other.
pub(super) const BESIDE: f32 = 640.0;
/// How tall each panel is then: the page scrolls.
const ALONE: f32 = 320.0;

pub fn grid(s: &State, k: &Kit, layer: &mut Vec<El>, board: &Board) -> El {
    if board.rows.is_empty() {
        let start = Button::new(i18n::display("dashboard.actions.start_editing"))
            .variant(ButtonVariant::Contrast)
            .on_press(storage::edit)
            .build(k)
            .key("dashboard-start");
        return ui::empty(
            k,
            &icons::LAYOUT_DASHBOARD,
            &i18n::display("dashboard.empty"),
            &i18n::display("view.dashboard.action.add_a_row_to_start_building_this_dashboard"),
            Some(start),
        );
    }
    let slice = &s.features.dashboard;
    let sizes = slice.sizes.get(&board.id).cloned().unwrap_or_default();
    let count = board.rows.len();
    let shares = sizes.row_shares(count);
    let measured = if slice.area[1] > 0.0 { slice.area[1] } else { 640.0 };
    let free = (measured - LINE * (count - 1) as f32 - 12.0).max(0.0);
    let narrow = super::room(s) < BESIDE;
    let mut rows = Vec::new();
    for (at, entry) in board.rows.iter().enumerate() {
        let vertical = entry.vertical || narrow;
        let least = if narrow { ALONE * entry.panels.len() as f32 } else { MIN_HEIGHT };
        let height = (free * shares[at] / 100.0).max(least);
        let key = entry.key();
        let mut panels = Vec::new();
        for (index, value) in entry.panels.iter().enumerate() {
            let drawn = panel::panel(s, k, layer, value, (at, index));
            let share = if entry.panels.len() == 1 {
                100.0
            } else if index == 0 {
                sizes.first_share(&key)
            } else {
                100.0 - sizes.first_share(&key)
            };
            if index == 1 {
                panels.push(split_line(&board.id, &key, vertical, height));
            }
            let drawn = drawn.grow(share).min_w(0.0).min_h(0.0);
            panels.push(if vertical { drawn.h(0.0).w_full() } else { drawn.w(0.0).h_full() });
        }
        let line = if vertical { col() } else { row() };
        rows.push(
            line.key(format!("dashboard-row-{at}"))
                .w_full()
                .h(height)
                .items_stretch()
                .children(panels),
        );
        if at + 1 < count {
            rows.push(row_line(k, &board.id, at, count, free));
        }
    }
    col()
        .key("dashboard-area")
        .w_full()
        .h_full()
        .min_h(0.0)
        .on_layout_tx(|s: &mut State, rect, _tx| {
            let area = [rect[2], rect[3]];
            if s.features.dashboard.area != area {
                s.features.dashboard.area = area;
            }
        })
        .child(
            col()
                .key("dashboard-rows")
                .w_full()
                .h_full()
                .px(12.0)
                .pb(12.0)
                .scroll(ScrollSpec::default())
                .children(rows),
        )
}

fn row_line(k: &Kit, board: &str, at: usize, count: usize, free: f32) -> El {
    let board = board.to_owned();
    let stepped = board.clone();
    el().key(format!("dashboard-row-line-{at}"))
        .w_full()
        .h(LINE)
        .cursor(Cursor::ResizeRow)
        .hover_fill(k.c.hover)
        .label(i18n::t("dashboard.actions.resize_row", "Resize row"))
        // Down moves the line down, as a drag would.
        .on_step(move |s: &mut State, by, _| {
            let sizes = s.features.dashboard.sizes.entry(stepped.clone()).or_default();
            let share = sizes.row_shares(count)[at] - by as f32 * STEP;
            sizes.drag_row(count, at, share);
            storage::persist_sizes(s);
        })
        .on_drag(move |s: &mut State, drag, _tx| {
            let sizes = s.features.dashboard.sizes.entry(board.clone()).or_default();
            match drag.phase {
                Phase::Down => drag.data = sizes.row_shares(count)[at],
                Phase::Move if free > 0.0 => {
                    sizes.drag_row(count, at, drag.data + drag.dy / free * 100.0);
                }
                Phase::Up => storage::persist_sizes(s),
                _ => {}
            }
        })
}

fn split_line(board: &str, row_key: &str, vertical: bool, height: f32) -> El {
    let (board, key) = (board.to_owned(), row_key.to_owned());
    let (stepped, stepped_key) = (board.clone(), key.clone());
    let line = el()
        .key(format!("dashboard-split-{row_key}"))
        .label(i18n::t("dashboard.actions.resize_panel", "Resize panel"))
        .on_step(move |s: &mut State, by, _| {
            // Down moves a stacked pair's line down; Right moves an upright one right.
            let by = if vertical { -by } else { by } as f32;
            let sizes = s.features.dashboard.sizes.entry(stepped.clone()).or_default();
            let share = sizes.first_share(&stepped_key) + by * STEP;
            sizes.split.insert(stepped_key.clone(), share.clamp(MIN_PANEL, 100.0 - MIN_PANEL));
            storage::persist_sizes(s);
        });
    let line = if vertical {
        line.w_full().h(LINE).cursor(Cursor::ResizeRow)
    } else {
        line.w(LINE).h_full().cursor(Cursor::ResizeColumn)
    };
    line.on_drag(move |s: &mut State, drag, _tx| {
        let width = s.features.dashboard.area[0];
        let sizes = s.features.dashboard.sizes.entry(board.clone()).or_default();
        match drag.phase {
            Phase::Down => drag.data = sizes.first_share(&key),
            Phase::Move => {
                let (moved, whole) = if vertical { (drag.dy, height) } else { (drag.dx, width) };
                if whole > 0.0 {
                    let share = drag.data + moved / whole * 100.0;
                    sizes.split.insert(key.clone(), share.clamp(MIN_PANEL, 100.0 - MIN_PANEL));
                }
            }
            Phase::Up => storage::persist_sizes(s),
        }
    })
}
