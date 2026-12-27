//! The table: a column per field, sortable while searching and resizable.

use std::cell::RefCell;
use std::rc::Rc;

use rune::{El, GrowthSpec, col, el, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu};

use crate::ui::ScrollList as _;
use super::super::control;
use super::super::details;
use super::super::layout::{self, Col, TableLayout};
use super::super::names;
use super::super::prefs;
use super::super::row::Row;
use super::super::time;
use super::menus;
use super::{detail, head, list, summary};
use crate::state::State;
use crate::ui::table_layout::{kit, menu as columns_menu};
use crate::ui::icons;
use crate::{i18n, shell, ui};

/// How much room the page leaves the columns.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Room {
    Narrow,
    Usual,
    Wide,
}

pub(super) fn room(s: &State) -> Room {
    let w = shell::page_width(s);
    if w > 0.0 && w < 560.0 {
        Room::Narrow
    } else if w > ui::SPREAD_FROM {
        Room::Wide
    } else {
        Room::Usual
    }
}

/// The names in the type column, which decide how wide it is.
const TYPE_KEYS: [&str; 6] = [
    "view.feed.filters.GPS",
    "view.feed.filters.Online",
    "view.feed.filters.Offline",
    "view.feed.filters.Status",
    "view.feed.filters.Avatar",
    "view.feed.filters.Bio",
];

fn default_width(column: Col, room: Room) -> f32 {
    let [narrow, usual, wide] = match column {
        Col::Date => {
            let date = kit::date_width(74.0, 8.0);
            [date, date.max(96.0), 180.0]
        }
        Col::Person => [78.0, 130.0, 320.0],
        Col::Type => {
            let named = kit::width_for(86.0, TYPE_KEYS, 6.6, 28.0);
            [24.0, named, 200.0]
        }
        Col::Detail => [140.0, 260.0, 260.0],
    };
    match room {
        Room::Narrow => narrow,
        Room::Usual => usual,
        Room::Wide => wide,
    }
}

pub(super) fn width_of(layout: &TableLayout, column: Col, room: Room) -> f32 {
    layout.width(column).unwrap_or_else(|| default_width(column, room))
}

/// Gives a cell its column's width; an unsized detail column takes the rest.
pub(super) fn sized(cell: El, layout: &TableLayout, column: Col, room: Room) -> El {
    match layout.width(column) {
        None if column == Col::Detail => cell.grow(1.0).w(0.0).min_w(0.0),
        Some(_) if room != Room::Narrow => cell.w(width_of(layout, column, room)).min_w(0.0),
        _ => cell.w(default_width(column, room)).min_w(0.0),
    }
}

/// Sorting applies to search results only; the live list stays newest first.
pub(super) fn sorting(s: &State) -> Option<(Col, bool)> {
    s.features.feed.main.query.is_search().then_some(s.features.feed.prefs.table.sort).flatten()
}

#[derive(PartialEq, Eq)]
struct SortKey {
    stream_rev: u64,
    row_count: usize,
    sort: Option<(Col, bool)>,
    roster_rev: u64,
    roster_len: usize,
    names_len: usize,
    first_id: String,
}

thread_local! {
    static SORT_CACHE: RefCell<Option<(SortKey, Rc<Vec<usize>>)>> = const { RefCell::new(None) };
}

/// Where each line of the table is found among the rows, cached across frames.
fn sorted(s: &State) -> Rc<Vec<usize>> {
    let stream = &s.features.feed.main;
    let sort = sorting(s);
    let key = SortKey {
        stream_rev: stream.revision,
        row_count: stream.rows.len(),
        sort,
        roster_rev: s.store.roster.revision,
        roster_len: s.store.roster.friends.len(),
        names_len: s.features.feed.names.len(),
        first_id: stream.rows.first().map(Row::id).unwrap_or_default(),
    };
    SORT_CACHE.with_borrow_mut(|slot| {
        if let Some((prev, cached)) = slot {
            if *prev == key {
                return Rc::clone(cached);
            }
        }
        let order: Vec<usize> = if let Some((column, descending)) = sort {
            let mut rows: Vec<(usize, &Row)> = stream.rows.iter().enumerate().collect();
            match column {
                Col::Date => rows.sort_by_key(|(_, item)| item.at_ms),
                Col::Type => rows.sort_by_key(|(_, item)| item.kind_key()),
                Col::Person => rows.sort_by_cached_key(|(_, item)| names::of(s, item).to_lowercase()),
                Col::Detail => {}
            }
            if descending {
                rows.reverse();
            }
            rows.into_iter().map(|(at, _)| at).collect()
        } else {
            (0..stream.rows.len()).collect()
        };
        let order = Rc::new(order);
        *slot = Some((key, Rc::clone(&order)));
        order
    })
}

fn change(s: &mut State, edit: impl FnOnce(&mut TableLayout)) {
    edit(&mut s.features.feed.prefs.table);
    prefs::save_table(s);
}

pub(super) fn set_sort(s: &mut State, sort: Option<(Col, bool)>) {
    change(s, |layout| layout.sort = sort);
}

pub fn build(s: &State, k: &Kit) -> El {
    let stream = &s.features.feed.main;
    if let Some(blank) = list::blank(s, k, stream) {
        return blank;
    }
    let layout = &s.features.feed.prefs.table;
    let order = sorted(s);
    // The rows, then the foot.
    let count = order.len() + 1;
    let height = if s.features.feed.prefs.compact_rows { 30.0 } else { 36.0 };
    let (keys, kit) = (order.clone(), k.clone());
    let body = col()
        .key("feed-table-rows")
        .w_full()
        .focus_group()
        .virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL)
        .virtual_rows(
            count,
            height,
            move |s: &State, index| {
                let row = keys.get(index).and_then(|at| s.features.feed.main.rows.get(*at));
                row.map_or_else(|| "foot".to_owned(), Row::id).into()
            },
            crate::ui::roomed(move |s: &State, index| {
                let row = order.get(index).and_then(|at| s.features.feed.main.rows.get(*at));
                row.map_or_else(|| list::foot(s, &kit), |item| line(s, &kit, item))
            }),
        )
        .virtual_rows_version((crate::i18n::moment::style(), crate::ui::measure::room().map(f32::to_bits), stream.revision, s.features.feed.tick, s.store.closed.revision, sorting(s).map(|(column, down)| (column.id(), down))))
        .on_visible_rows(move |s: &mut State, range| control::seen(s, None, &range, count))
        .growth(GrowthSpec::default());
    let compact = room(s) == Room::Narrow;
    col()
        .key("feed-table")
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(if compact { 6.0 } else { 12.0 })
        .children(list::latest_pill(k, stream, None, "feed-table-scroll".to_owned()))
        .child(head::build(s, k, layout))
        .child(
            col()
                .key("feed-table-scroll")
                .w_full()
                .grow(1.0)
                .h(0.0)
                .scroll_list("feed-table-scroll")
                .child(body),
        )
}

fn line(s: &State, k: &Kit, item: &Row) -> El {
    let id = item.id();
    let layout = &s.features.feed.prefs.table;
    let prefs = &s.features.feed.prefs;
    let room = room(s);
    let compact = room == Room::Narrow;
    let height = if prefs.compact_rows { 30.0 } else { 36.0 };
    let open = s.features.feed.expanded.contains(&id);
    let name = names::of(s, item);
    let expander = if item.can_expand() {
        let chevron = if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
        let row_id = id.clone();
        IconButton::new(chevron)
            .variant(IconButtonVariant::GhostMuted)
            .label(i18n::display("dialog.avatar.info.sections.details"))
            .on_press(move |s: &mut State| details::toggle(s, &row_id))
            .build(k)
            .key(format!("feed-expand-{id}"))
    } else {
        el().w(28.0)
    };
    let menu_row = id.clone();
    let more_row = id.clone();
    let mut line = row()
        .key(format!("feed-line-{id}"))
        .label(name.clone())
        .w_full()
        .h(height)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_secondary_press(move |s: &mut State, at, _| menus::open_at(s, None, &menu_row, at))
        .child(row().w(if compact { 22.0 } else { 28.0 }).center().child(expander));
    if s.features.feed.fresh.contains(&id) {
        line = line.fill(k.c.surface_raised);
    }
    for column in layout.visible() {
        let content = match column {
            Col::Date => text(time::short(item.at_ms))
                .key(format!("feed-date-{id}"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .help(time::full(item.at_ms))
                .truncate(),
            Col::Person => {
                let (user, title) = (item.user_id.clone(), name.clone());
                let who = item.user_id.clone();
                let press = text(name.clone())
                    .key(format!("feed-who-{id}"))
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base)
                    .truncate()
                    .role("button")
                    .label(name.clone())
                    .hover_fill(k.c.hover)
                    .on_press_tx(move |s: &mut State, tx| {
                        super::super::actions::open_person(s, &user, &title, tx);
                    });
                shell::person_hover(press, format!("feed-who-{id}"), &who)
            }
            Col::Type => {
                let mut cell = row()
                    .gap(4.0)
                    .items_center()
                    .child(rune::icon(summary::kind_icon(item.kind), 12.0).color(k.c.icon_faint));
                if !compact {
                    cell = cell.child(
                        text(item.kind.map(|kind| kind.label()).unwrap_or_default())
                            .font(k.ty.small)
                            .color(k.c.text_muted)
                            .truncate(),
                    );
                }
                cell
            }
            Col::Detail => summary::build(s, k, item, "table"),
        };
        let cell_px = if compact { 4.0 } else { 6.0 };
        line = line.child(sized(row().px(cell_px).items_center().child(content), layout, column, room));
    }
    let more =
        IconButton::new(&icons::ELLIPSIS)
            .variant(IconButtonVariant::GhostMuted)
            .label(i18n::display("accessibility.more"))
            .on_press_tx(move |s: &mut State, tx| menus::open_here(s, None, &more_row, tx))
            .build(k)
            .key(format!("feed-more-{id}"));
    let line = line.child(row().w(28.0).center().child(more));
    col()
        .key(format!("feed-table-entry-{id}"))
        .w_full()
        .child(line)
        .children((open && item.can_expand()).then(|| detail::build(s, k, item)))
}

/// The column checklist, the lock and the reset, shared by both menus.
pub fn options(s: &State, menu: Menu) -> Menu {
    columns_menu::options(layout::Menu, s, menu)
}

/// The menu of one column's heading.
pub fn header_menu(s: &State, menu: Menu, column: Col) -> Menu {
    columns_menu::header(layout::Menu, s, menu, column.id())
}
