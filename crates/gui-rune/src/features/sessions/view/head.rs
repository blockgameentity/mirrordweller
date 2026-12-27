//! The table's headings: press to sort, drag the grip to reorder, drag the
//! edge to resize.

use rune::{Cursor, El, Phase, el, row, text};
use rune_kit::Kit;

use super::super::layout::{Col, Layout};
use super::super::{control, prefs};
use super::menus::{self, Target};
use super::table::sized;
use crate::state::State;
use crate::ui::icons;

const MIN_WIDTH: f32 = 60.0;
const MAX_WIDTH: f32 = 600.0;

fn width_of(layout: &Layout, column: Col, narrow: bool) -> f32 {
    layout.width_in(column, narrow).unwrap_or_else(|| column.default_width())
}

/// The column a heading dragged `dx` points sideways now stands over.
fn drop_target(layout: &Layout, column: Col, dx: f32, narrow: bool) -> Option<Col> {
    let shown: Vec<Col> = layout.visible().collect();
    let from = shown.iter().position(|it| *it == column)?;
    let beyond: Vec<Col> = if dx > 0.0 {
        shown[from + 1..].to_vec()
    } else {
        shown[..from].iter().rev().copied().collect()
    };
    let mut travelled = 0.0;
    let mut target = None;
    for other in beyond {
        let width = width_of(layout, other, narrow);
        // Passing a neighbour's middle takes its place.
        if dx.abs() < travelled + width / 2.0 {
            break;
        }
        travelled += width;
        target = Some(other);
    }
    target
}

pub fn build(s: &State, k: &Kit, layout: &Layout) -> El {
    let mut head = row()
        .key("sessions-table-head")
        .w_full()
        .h(30.0)
        .items_center()
        .border(1.0, k.c.border_muted)
        .radius(6.0);
    for column in layout.visible() {
        head = head.child(sized(cell(s, k, layout, column), s, column));
    }
    head
}

fn cell(s: &State, k: &Kit, layout: &Layout, column: Col) -> El {
    let (sorted, descending) = s.features.sessions.prefs.layout.sort;
    let arrow = (sorted == column)
        .then_some(if descending { &icons::ARROW_DOWN } else { &icons::ARROW_UP });
    let mut title = row()
        .key(format!("sessions-head-{}", column.id()))
        .label(column.label())
        .grow(1.0)
        .w(0.0)
        .h_full()
        .px(6.0)
        .gap(4.0)
        .items_center()
        .help(column.label())
        .children(
            (!(column == Col::Type && s.features.sessions.narrow()))
                .then(|| text(column.label()).font(k.ty.small_medium).color(k.c.text_muted).truncate()),
        )
        .children(arrow.map(|arrow| rune::icon(arrow, 12.0).color(k.c.text_accent)))
        .on_secondary_press(move |s: &mut State, at, _| {
            menus::open_at(s, Target::Header(column), at);
        });
    if column.sortable() {
        title = title.role("button").hover_fill(k.c.hover).on_press(move |s: &mut State| {
            let (sorted, descending) = s.features.sessions.prefs.layout.sort;
            let next = if sorted == column { !descending } else { column == Col::Date };
            control::set_sort(s, column, next);
        });
    }
    let grip = (!layout.locked).then(|| {
        el().key(format!("sessions-grip-{}", column.id()))
            .h_full()
            .w(12.0)
            .center()
            .cursor(Cursor::Grab)
            .child(rune::icon(&icons::GRIP_VERTICAL, 11.0).color(k.c.icon_faint).group_opacity(0.0, 1.0))
            .on_drag(move |s: &mut State, drag, _tx| {
                let slice = &s.features.sessions;
                let target = drop_target(&slice.prefs.layout, column, drag.dx, slice.narrow());
                if drag.phase != Phase::Up {
                    // Shows where the heading would land.
                    s.features.sessions.drop_on = target;
                    return;
                }
                s.features.sessions.drop_on = None;
                if let Some(target) = target {
                    s.features.sessions.prefs.layout.move_to(column, target);
                    s.features.sessions.revision += 1;
                    prefs::save_layout(s);
                }
            })
    });
    // The action column keeps its width, as in React.
    let handle = (column != Col::Action).then(|| resize_handle(k, column));
    let landing = s.features.sessions.drop_on == Some(column);
    // The grip follows the title, so that a heading starts where its values do.
    let cell = row().h_full().hover_group().child(title).children(grip).children(handle);
    if landing {
        cell.fill(k.c.hover)
    } else {
        cell
    }
}

/// Drag it, or focus it and press the arrows (Shift for bigger steps).
fn resize_handle(k: &Kit, column: Col) -> El {
    el().key(format!("sessions-resize-{}", column.id()))
        .role("separator")
        .label(column.label())
        .focusable(true)
        .w(6.0)
        .h_full()
        .hover_fill(k.c.border_strong)
        .on_drag(move |s: &mut State, drag, _tx| match drag.phase {
            Phase::Down => drag.data = current(s, column),
            Phase::Move => resize(s, column, drag.data + drag.dx),
            Phase::Up => prefs::save_layout(s),
        })
        .on_key(move |s: &mut State, event, _tx| {
            let step = if event.mods.shift { 32.0 } else { 16.0 };
            let delta = match event.key {
                rune::Key::Left => -step,
                rune::Key::Right => step,
                _ => return false,
            };
            let width = current(s, column) + delta;
            resize(s, column, width);
            prefs::save_layout(s);
            true
        })
}

fn current(s: &State, column: Col) -> f32 {
    let slice = &s.features.sessions;
    width_of(&slice.prefs.layout, column, slice.narrow())
}

fn resize(s: &mut State, column: Col, width: f32) {
    s.features.sessions.prefs.layout.set_width(column, width.clamp(MIN_WIDTH, MAX_WIDTH));
    s.features.sessions.revision += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_takes_the_place_it_was_dragged_past() {
        let layout = Layout::default();
        assert_eq!(drop_target(&layout, Col::Date, 10.0, false), None);
        assert_eq!(drop_target(&layout, Col::Date, 60.0, false), Some(Col::Type));
        assert_eq!(drop_target(&layout, Col::User, -200.0, false), Some(Col::Date));
    }

    #[test]
    fn hiding_detail_hands_the_spare_width_to_user() {
        let mut layout = Layout::default();
        assert_eq!(layout.stretch(), Some(Col::Detail));
        layout.toggle(Col::Detail);
        assert_eq!(layout.stretch(), Some(Col::User));
    }
}
