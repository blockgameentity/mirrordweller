//! The table's headings: press to sort, drag the grip to reorder, drag the
//! edge to resize.

use rune::{Cursor, El, Phase, PointerPress, el, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit};

use super::super::layout::{Col, TableLayout};
use super::super::prefs;
use super::menus::{MenuAt, Target};
use super::table::{Room, room, set_sort, sized, sorting, width_of};
use crate::state::State;
use crate::ui::icons;
use crate::i18n;

const MIN_WIDTH: f32 = 80.0;
const MAX_WIDTH: f32 = 600.0;

/// The column a heading dragged `dx` points sideways now stands over.
fn drop_target(layout: &TableLayout, column: Col, dx: f32, room: Room) -> Option<Col> {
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
        let width = width_of(layout, other, room);
        // Passing a neighbour's middle takes its place.
        if dx.abs() < travelled + width / 2.0 {
            break;
        }
        travelled += width;
        target = Some(other);
    }
    target
}

pub fn build(s: &State, k: &Kit, layout: &TableLayout) -> El {
    let room = room(s);
    let compact = room == Room::Narrow;
    let mut head = row()
        .key("feed-table-head")
        .w_full()
        .h(30.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(el().w(if compact { 22.0 } else { 28.0 }));
    for column in layout.visible() {
        head = head.child(sized(cell(s, k, layout, column, room), layout, column, room));
    }
    head.child(el().w(28.0))
}

fn cell(s: &State, k: &Kit, layout: &TableLayout, column: Col, room: Room) -> El {
    let compact = room == Room::Narrow;
    let searching = s.features.feed.main.query.is_search();
    let order = sorting(s).filter(|(sorted, _)| *sorted == column).map(|(_, desc)| desc);
    let arrow = order.map(|desc| if desc { &icons::ARROW_DOWN } else { &icons::ARROW_UP });
    let mut title = row()
        .key(format!("feed-head-{}", column.id()))
        .role("button")
        .label(column.label())
        .grow(1.0)
        .w(0.0)
        .h_full()
        .px(if compact { 4.0 } else { 6.0 })
        .gap(4.0)
        .items_center()
        .hover_fill(k.c.hover);
    if !(compact && column == Col::Type) {
        title = title.child(text(column.label()).font(k.ty.small_medium).color(k.c.text_muted).truncate());
    }
    title = title
        .children(arrow.map(|arrow| rune::icon(arrow, 12.0).color(k.c.text_accent)))
        .on_secondary_press(move |s: &mut State, at, _| {
            s.features.feed.menu = Some(MenuAt { target: Target::Header(column), at });
        });
    if searching && column.sortable() {
        title = title.on_press(move |s: &mut State| {
            // Ascending, then descending, then none.
            let next = match s.features.feed.prefs.table.sort {
                Some((sorted, false)) if sorted == column => Some((column, true)),
                Some((sorted, true)) if sorted == column => None,
                _ => Some((column, false)),
            };
            set_sort(s, next);
        });
    }
    if compact {
        return row().h_full().items_center().child(title);
    }
    let grip = (!layout.locked).then(|| {
        el().key(format!("feed-grip-{}", column.id()))
            .h_full()
            .w(14.0)
            .center()
            .cursor(Cursor::Grab)
            .child(rune::icon(&icons::GRIP_VERTICAL, 12.0).color(k.c.icon_faint).group_opacity(0.0, 1.0))
            .on_drag(move |s: &mut State, drag, _tx| {
                if drag.phase != Phase::Up {
                    return;
                }
                let table = &mut s.features.feed.prefs.table;
                if let Some(target) = drop_target(table, column, drag.dx, room) {
                    table.move_to(column, target);
                    prefs::save_table(s);
                }
            })
    });
    let handle = el()
        .key(format!("feed-resize-{}", column.id()))
        .w(6.0)
        .h_full()
        .hover_fill(k.c.border_strong)
        .on_drag(move |s: &mut State, drag, _tx| match drag.phase {
            Phase::Down => drag.data = width_of(&s.features.feed.prefs.table, column, room),
            Phase::Move => {
                let width = (drag.data + drag.dx).clamp(MIN_WIDTH, MAX_WIDTH);
                s.features.feed.prefs.table.set_width(column, width);
            }
            Phase::Up => prefs::save_table(s),
        });
    // The same menu as the right button, within reach of the keyboard.
    let label = i18n::labelled(i18n::display("accessibility.more"), column.label());
    let more = IconButton::new(&icons::CHEVRON_DOWN)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .on_press_tx(move |s: &mut State, tx| {
            let at = tx
                .press_point()
                .map_or(PointerPress { x: 240.0, y: 160.0 }, |point| point.window());
            s.features.feed.menu = Some(MenuAt { target: Target::Header(column), at });
        })
        .build(k)
        .key(format!("feed-head-more-{}", column.id()))
        .size(18.0, 18.0);
    // The grip follows the title, so that a heading starts where its values do.
    row().h_full().items_center().hover_group().child(title).children(grip).child(more).child(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_takes_the_place_it_was_dragged_past() {
        let layout = TableLayout::default();
        assert_eq!(drop_target(&layout, Col::Date, 10.0, Room::Usual), None);
        assert_eq!(drop_target(&layout, Col::Date, 100.0, Room::Usual), Some(Col::Person));
        assert_eq!(drop_target(&layout, Col::Type, -250.0, Room::Usual), Some(Col::Date));
    }
}
