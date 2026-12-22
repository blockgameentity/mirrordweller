//! The table: a column per field, sortable while searching, resizable and paged.

use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit, Menu, MenuItem, Select, Spinner};

use super::super::control;
use super::super::details;
use super::super::layout::{Col, TableLayout};
use super::super::names;
use super::super::prefs;
use super::super::row::Row;
use super::super::time;
use super::menus;
use super::{detail, head, list, now_ms, summary};
use crate::state::State;
use crate::ui::icons;
use crate::i18n;

const DEFAULT_PAGE: usize = 20;

fn default_width(column: Col) -> f32 {
    match column {
        Col::Date => 130.0,
        Col::Person => 170.0,
        Col::Type => 100.0,
        Col::Detail => 260.0,
    }
}

pub(super) fn width_of(layout: &TableLayout, column: Col) -> f32 {
    layout.width(column).unwrap_or_else(|| default_width(column))
}

/// Gives a cell its column's width; an unsized detail column takes the rest.
pub(super) fn sized(cell: El, layout: &TableLayout, column: Col) -> El {
    match layout.width(column) {
        None if column == Col::Detail => cell.grow(1.0).w(0.0).min_w(0.0),
        _ => cell.w(width_of(layout, column)).min_w(0.0),
    }
}

fn page_size(s: &State) -> usize {
    let prefs = &s.features.feed.prefs;
    let wanted = if prefs.table.page_size == 0 { DEFAULT_PAGE } else { prefs.table.page_size };
    prefs::nearest(&prefs.page_sizes, wanted).max(1)
}

/// Sorting applies to search results only; the live list stays newest first.
pub(super) fn sorting(s: &State) -> Option<(Col, bool)> {
    s.features.feed.main.query.is_search().then_some(s.features.feed.prefs.table.sort).flatten()
}

fn sorted<'a>(s: &'a State) -> Vec<&'a Row> {
    let mut rows: Vec<&Row> = s.features.feed.main.rows.iter().collect();
    if let Some((column, descending)) = sorting(s) {
        match column {
            Col::Date => rows.sort_by_key(|item| item.at_ms),
            Col::Type => rows.sort_by_key(|item| item.kind_key()),
            Col::Person => rows.sort_by_cached_key(|item| names::of(s, item).to_lowercase()),
            Col::Detail => {}
        }
        if descending {
            rows.reverse();
        }
    }
    rows
}

fn change(s: &mut State, edit: impl FnOnce(&mut TableLayout)) {
    edit(&mut s.features.feed.prefs.table);
    prefs::save_table(s);
}

pub(super) fn set_sort(s: &mut State, sort: Option<(Col, bool)>) {
    change(s, |layout| layout.sort = sort);
    s.features.feed.table_page = 0;
}

fn turn_to(s: &mut State, page: usize) {
    s.features.feed.table_page = page;
    // Only the first page counts as being at the newest entries.
    let range = if page == 0 { 0..0 } else { 2..2 };
    control::seen(s, None, &range, 0);
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let stream = &s.features.feed.main;
    if let Some(blank) = list::blank(s, k, stream) {
        return blank;
    }
    let layout = &s.features.feed.prefs.table;
    let rows = sorted(s);
    let size = page_size(s);
    let pages = rows.len().div_ceil(size).max(1);
    let page = s.features.feed.table_page.min(pages - 1);
    let body = col()
        .key("feed-table-rows")
        .w_full()
        .children(rows.iter().skip(page * size).take(size).map(|item| line(s, k, item)));
    col()
        .key("feed-table")
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(12.0)
        .children(list::latest_pill(k, stream, None, "feed-table-scroll".to_owned()))
        .child(head::build(s, k, layout))
        .child(
            col()
                .key("feed-table-scroll")
                .w_full()
                .grow(1.0)
                .h(0.0)
                .scroll(ScrollSpec::default())
                .child(body),
        )
        .child(footer(s, k, layer, page, pages))
}

fn line(s: &State, k: &Kit, item: &Row) -> El {
    let id = item.id();
    let layout = &s.features.feed.prefs.table;
    let prefs = &s.features.feed.prefs;
    let height = if prefs.compact_rows { 30.0 } else { 36.0 };
    let open = s.features.feed.expanded.contains(&id);
    let name = names::of(s, item);
    let expander = if item.can_expand() {
        let chevron = if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
        let row_id = id.clone();
        IconButton::new(chevron)
            .label(i18n::t("ui.feed.details", "Details"))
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
        .child(row().w(28.0).center().child(expander));
    if s.features.feed.fresh.contains(&id) {
        line = line.fill(k.c.surface_raised);
    }
    for column in layout.visible() {
        let content = match column {
            Col::Date => text(time::short(item.at_ms, now_ms(), prefs.hour12))
                .key(format!("feed-date-{id}"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .help(time::full(item.at_ms, prefs.hour12))
                .truncate(),
            Col::Person => {
                let (user, title) = (item.user_id.clone(), name.clone());
                text(name.clone())
                    .key(format!("feed-who-{id}"))
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base)
                    .truncate()
                    .role("button")
                    .label(name.clone())
                    .hover_fill(k.c.hover)
                    .on_press_tx(move |s: &mut State, tx| {
                        super::super::actions::open_person(s, &user, &title, tx);
                    })
            }
            Col::Type => row()
                .gap(4.0)
                .items_center()
                .child(rune::icon(summary::kind_icon(item.kind), 12.0).color(k.c.icon_faint))
                .child(
                    text(item.kind.map(|kind| kind.label()).unwrap_or_default())
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .truncate(),
                ),
            Col::Detail => summary::build(s, k, item, "table"),
        };
        line = line.child(sized(row().px(6.0).items_center().child(content), layout, column));
    }
    let line = line.child(
        IconButton::new(&icons::ELLIPSIS)
            .label(i18n::display("nav_tooltip.more"))
            .help(i18n::display("nav_tooltip.more"))
            .on_press_tx(move |s: &mut State, tx| menus::open_here(s, None, &more_row, tx))
            .build(k)
            .key(format!("feed-more-{id}")),
    );
    col()
        .key(format!("feed-table-entry-{id}"))
        .w_full()
        .child(line)
        .children((open && item.can_expand()).then(|| detail::build(s, k, item)))
}

fn footer(s: &State, k: &Kit, layer: &mut Vec<El>, page: usize, pages: usize) -> El {
    let stream = &s.features.feed.main;
    let prefs = &s.features.feed.prefs;
    let mut count = format!("{} {}", stream.rows.len(), i18n::display("view.feed.label.rows"));
    if stream.query.favorites_only {
        count.push_str(" · ");
        count.push_str(&i18n::display("view.feed.toolbar.grouped_friends_only"));
    }
    let labels: Vec<String> = prefs.page_sizes.iter().map(usize::to_string).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let shown = page_size(s).to_string();
    let size = Select::new("feed-page-size", &labels)
        .label(i18n::display("table.pagination.rows_per_page"))
        .width(80.0)
        .current(Some(shown.as_str()))
        .open(s.ui.is_open("feed-page-size"))
        .on_toggle(|s: &mut State| s.ui.toggle("feed-page-size"))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(|s: &mut State, picked: &str, _tx| {
            s.ui.open = None;
            if let Ok(size) = picked.parse() {
                change(s, |layout| layout.page_size = size);
                turn_to(s, 0);
            }
        })
        .build(k, layer);
    let more = stream.wants_older(control::limits(s)).is_some();
    let previous = Button::new(i18n::display("table.pagination.previous"))
        .variant(ButtonVariant::Ghost)
        .disabled(page == 0)
        .on_press(move |s: &mut State| turn_to(s, page.saturating_sub(1)))
        .build(k)
        .key("feed-page-previous");
    let next = Button::new(i18n::display("table.pagination.next"))
        .variant(ButtonVariant::Ghost)
        .disabled(page + 1 >= pages && !more)
        .on_press(move |s: &mut State| {
            if page + 1 >= pages {
                control::load_older(s, None);
            }
            turn_to(s, page + 1);
        })
        .build(k)
        .key("feed-page-next");
    row()
        .key("feed-table-foot")
        .w_full()
        .py(6.0)
        .gap(8.0)
        .items_center()
        .child(text(count).font(k.ty.small).color(k.c.text_faint).truncate().grow(1.0).w(0.0))
        .children(stream.loading_older.then(|| Spinner::new().build(k)))
        .child(size)
        .child(previous)
        .child(text(format!("{}/{pages}", page + 1)).font(k.ty.small).color(k.c.text_muted))
        .child(next)
}

/// The column checklist, the lock and the reset, shared by both menus.
pub fn options(s: &State, mut menu: Menu) -> Menu {
    let layout = &s.features.feed.prefs.table;
    let visible = layout.visible().count();
    menu = menu.group_label(i18n::display("table.label.columns"));
    for column in layout.order.clone() {
        let on = !layout.hidden.contains(&column);
        menu = menu.item(
            MenuItem::new(column.label())
                .checked(on)
                .disabled(on && visible == 1)
                .on_select_tx(move |s: &mut State, _| {
                    s.features.feed.menu = None;
                    change(s, |layout| layout.toggle(column));
                }),
        );
    }
    menu.separator()
        .item(
            MenuItem::new(i18n::display("table.label.lock_column_order"))
                .checked(layout.locked)
                .on_select_tx(|s: &mut State, _| {
                    s.features.feed.menu = None;
                    change(s, |layout| layout.locked = !layout.locked);
                }),
        )
        .item(MenuItem::new(i18n::display("table.action.reset_columns")).on_select_tx(
            |s: &mut State, _| {
                s.features.feed.menu = None;
                change(s, |layout| {
                    let size = layout.page_size;
                    *layout = TableLayout { page_size: size, ..TableLayout::default() };
                });
            },
        ))
}

fn entry(label: &str, run: impl Fn(&mut State) + 'static) -> MenuItem {
    MenuItem::new(i18n::display(label)).on_select_tx(move |s: &mut State, _| {
        s.features.feed.menu = None;
        run(s);
    })
}

/// The menu of one column's heading.
pub fn header_menu(s: &State, mut menu: Menu, column: Col) -> Menu {
    if s.features.feed.main.query.is_search() && column.sortable() {
        menu = menu
            .item(entry("table.action.sort_ascending", move |s| {
                set_sort(s, Some((column, false)));
            }))
            .item(entry("table.action.sort_descending", move |s| {
                set_sort(s, Some((column, true)));
            }))
            .item(entry("table.action.clear_sort", |s| set_sort(s, None)))
            .separator();
    }
    let layout = &s.features.feed.prefs.table;
    menu = menu
        .item(
            entry("table.action.move_column_left", move |s| {
                change(s, |layout| layout.shift(column, -1));
            })
            .disabled(layout.locked),
        )
        .item(
            entry("table.action.move_column_right", move |s| {
                change(s, |layout| layout.shift(column, 1));
            })
            .disabled(layout.locked),
        )
        .item(
            entry("table.action.hide_column", move |s| change(s, |layout| layout.toggle(column)))
                .disabled(layout.visible().count() == 1),
        )
        .separator();
    options(s, menu)
}
