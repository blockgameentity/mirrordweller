//! The feed page's toolbar and body, from `src/features/feed/FeedPage.tsx`.

use rune::tok::{radius, space, type_};
use rune::{El, ScrollSpec, col, el, row, spacer, text};

use crate::state::State;
use crate::theme::{self, Palette};

/// `FeedPage`: the toolbar, then the rows under it. An empty feed shows the
/// `EmptyState` instead of a table, as the page's body does.
pub fn feed(s: &State, p: &Palette) -> Vec<El> {
    let mut out = vec![feed_toolbar(s, p)];
    // `FeedFirstRunTip` sits above the body, as the alert does.
    if let Some(tip) = crate::feedempty::first_run_tip(s, p) {
        out.push(tip);
    }
    // `FeedColumnsMode`: the saved columns replace the table entirely.
    if s.feed_view_mode == "columns" {
        out.push(crate::feedcolumnsview::columns(s, p));
        return out;
    }
    if s.feed_rows.is_empty() {
        out.push(empty_body(s, p));
        return out;
    }
    out.push(feed_table(s, p));
    out
}

/// `FeedTableShell`'s empty body: the spinner while the query runs, the
/// favorites-hydrating note, the query error, or the `FeedEmptyState`.
fn empty_body(s: &State, p: &Palette) -> El {
    let message = match s.feed_load_status.as_str() {
        "running" => "view.feed.loading.loading_feed_rows",
        // The favorites-only feed waits for its favorites before it can say the
        // feed is empty.
        _ if s.feed_favorites_only && !s.feed_favorites_loaded => {
            "view.feed.label.favorites_are_still_hydrating"
        }
        "error" => "view.feed.error.feed_query_failed",
        _ => return crate::feedempty::empty(s, p),
    };
    let running = s.feed_load_status == "running";
    let mut content = row()
        .key("feed-empty-status")
        .items_center()
        .gap(space::S2)
        .child(
            text(message.to_owned())
                .key("feed-empty-message")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    if running {
        content = content.child(
            el()
                .key("feed-empty-spinner")
                .size(14.0, 14.0)
                .radius(7.0)
                .border(2.0, p.accent),
        );
    }
    el()
        .key("feed-empty")
        .w_full()
        .min_h(crate::page_scaffold::EmptyVariant::Table.min_height())
        .padding(space::S3)
        .center()
        .radius(radius::MD)
        .border(1.0, p.theme.card_border)
        .child(content)
}

/// `PageFooter`: the row count and the favorites-only note under the table.
fn footer(s: &State, p: &Palette) -> El {
    let mut label = format!("{} view.feed.label.rows", s.feed_rows.len());
    if s.feed_favorites_only {
        label.push_str(" · view.feed.label.favorites_only");
    }
    row()
        .key("feed-footer")
        .w_full()
        .items_center()
        .justify_between()
        .gap(space::S3)
        .child(
            text(label)
                .key("feed-row-count")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        )
}

/// The row count the pager reads, kept in step with the rows on screen.
#[must_use]
pub fn pagination_for(s: &State) -> crate::pagination::Pagination {
    let mut page = s.feed_pagination;
    page.row_count = s.feed_rows.len();
    let pages = page.page_count();
    if page.page_index >= pages {
        page.page_index = pages - 1;
    }
    page
}

/// One step of the pager, clamped: the row count lives on the state's rows, so
/// the paging maths runs against the pagination derived from them.
fn step_page(s: &mut State, delta: i32) {
    let mut page = pagination_for(s);
    if delta < 0 {
        page.previous();
    } else {
        page.next();
    }
    s.feed_pagination = page;
}

/// The body's table: the five `useFeedColumns` columns, the expander first, as
/// `FeedTable` makes its time column sortable.
fn feed_table(s: &State, p: &Palette) -> El {
    // `useFeedColumns`: the five columns, expander first. The sortable set and
    // the sort's keys come from the same declaration, so a header sorts the
    // value its cell shows.
    let columns = crate::feedcolumnsdefs::columns(false);
    let rows = crate::feedrows::sorted_rows(
        &s.feed_rows,
        s.feed_sorted_column.as_deref(),
        s.feed_sorted_descending,
    );
    let known: Vec<String> = columns
        .iter()
        .map(|column| column.id.to_owned())
        .collect();
    let data = crate::components::TableData {
        columns: known.clone(),
        rows: rows
            .iter()
            .map(|entry| {
                vec![
                    crate::components::Cell {
                        column: "expander".into(),
                        // The chevron turns once the row's diff is open.
                        text: if s.feed_expanded_index.is_some() {
                            "v"
                        } else {
                            ">"
                        }
                        .to_owned(),
                        numeric: true,
                    },
                    crate::components::Cell {
                        column: "created_at".into(),
                        text: entry.meta.clone(),
                        numeric: true,
                    },
                    crate::components::Cell {
                        column: "displayName".into(),
                        text: entry.primary.clone(),
                        numeric: false,
                    },
                    crate::components::Cell {
                        column: "type".into(),
                        text: entry.kind.clone(),
                        numeric: false,
                    },
                    crate::components::Cell {
                        column: "detail".into(),
                        text: entry.secondary.clone(),
                        numeric: false,
                    },
                ]
            })
            .collect(),
        selected: None,
        sortable: columns
            .iter()
            .filter(|column| column.sortable)
            .map(|column| column.id.to_owned())
            .collect(),
        sorted_by: s
            .feed_sorted_column
            .as_ref()
            .map(|column| (column.clone(), s.feed_sorted_descending)),
        // `FeedTableShell` makes a row clickable only when it can expand; the
        // press opens that record's diff row.
        on_row_press: Some(|s: &mut State, index: usize| {
            let page = pagination_for(s);
            let first = page.page_index * page.page_size;
            let ordered = crate::feedrows::sorted_rows(
                &s.feed_rows,
                s.feed_sorted_column.as_deref(),
                s.feed_sorted_descending,
            );
            let Some(row) = ordered.get(first + index) else {
                return;
            };
            // The press index is display order, so it maps back to the record.
            let at = s
                .feed_rows
                .iter()
                .position(|entry| std::ptr::eq(entry, *row))
                .unwrap_or(first + index);
            // A second press on the row that is already open closes it.
            let next = !s.feed_expanded_index.is_some_and(|open| open == at);
            s.feed_expanded_index = next.then_some(at);
            s.feed_expanded = if next {
                s.feed_diffs
                    .iter()
                    .find(|(row_at, _)| *row_at == at)
                    .map(|(_, diff)| diff.clone())
            } else {
                None
            };
        }),
        on_sort: Some(|s: &mut State, column: &str| {
            let current = s
                .feed_sorted_column
                .as_ref()
                .filter(|value| value.as_str() == column)
                .map(|_| s.feed_sorted_descending);
            match crate::components::next_sort_direction(current, true) {
                Some(descending) => {
                    s.feed_sorted_column = Some(column.to_owned());
                    s.feed_sorted_descending = descending;
                    s.feed_sort_ascending = !descending;
                }
                None => {
                    s.feed_sorted_column = None;
                    s.feed_sort_ascending = true;
                }
            }
        }),
    };
    let visible: Vec<String> = known
        .iter()
        .filter(|column| crate::tableviewmenu::is_visible(&s.table_hidden_columns, column))
        .cloned()
        .collect();
    // Only the current page's window is drawn, as `getPaginationRowModel`
    // slices the rows before the table renders them.
    let page = pagination_for(s);
    let page = &page;
    let first = page.page_index * page.page_size;
    let mut data = data;
    data.rows = data
        .rows
        .into_iter()
        .skip(first)
        .take(page.page_size)
        .collect();
    let table = crate::components::table(p, "feed-table", &data, &visible, "No entries");
    // The rows scroll inside a fixed viewport, as the web page's table body
    // does, so the pager under them stays on screen however many rows there are.
    col()
        .key("feed-table-body")
        .w_full()
        .gap(space::S2)
        .child(
            el()
                .key("feed-table-scroll")
                .w_full()
                .h(theme::TABLE_VIEWPORT_HEIGHT)
                .scroll(ScrollSpec::default())
                // `FeedExpandedRow` hangs below the row that opened it, inside
                // the same scroll so it moves with its record.
                .child(table)
                // The slot is always there so closing a record leaves no
                // stale sibling behind; only its contents change.
                .children(match crate::feedexpanded::for_state(s, p) {
                    Some(expanded) => vec![expanded],
                    None => Vec::new(),
                }),
        )
        .child(footer(s, p))
        .child(crate::pagination::bar(
            p,
            "feed-pagination",
            page,
            &crate::pagination::PAGE_SIZES,
            |s: &mut State| step_page(s, -1),
            |s: &mut State| step_page(s, 1),
            |s: &mut State, size| {
                let mut page = pagination_for(s);
                page.set_page_size(size);
                s.feed_pagination = page;
            },
        ))
}

/// `FEED_FILTER_TYPES`, in declaration order.
const FEED_FILTER_TYPES: [(&str, &str); 6] = [
    ("GPS", "view.feed.filters.GPS"),
    ("Online", "view.feed.filters.Online"),
    ("Offline", "view.feed.filters.Offline"),
    ("Status", "view.feed.filters.Status"),
    ("Avatar", "view.feed.filters.Avatar"),
    ("Bio", "view.feed.filters.Bio"),
];

/// `FeedToolbar`: the view-mode toggle and the filter chips on the left, the
/// search box and the date range in the middle, the column menu on the right.
fn feed_toolbar(s: &State, p: &Palette) -> El {
    use crate::toolbar_controls as tc;

    let views = tc::views("feed-toolbar-views").child(tc::segmented(
        "feed-view-mode",
        p,
        &s.feed_view_mode,
        &[
            ("table", "view.feed.modes.table"),
            ("columns", "view.feed.modes.columns"),
        ],
        |s: &mut State, value: &str| s.feed_view_mode = value.to_owned(),
    ));
    let mut views = views;
    if let Some(chips) = tc::filter_chips(
        "feed-chips",
        p,
        &s.feed_filters,
        &FEED_FILTER_TYPES,
        s.feed_favorites_only,
        false,
        |s: &mut State, value: &str| {
            if let Some(index) = s.feed_filters.iter().position(|entry| entry == value) {
                s.feed_filters.remove(index);
            } else {
                s.feed_filters.push(value.to_owned());
            }
        },
        |s: &mut State| s.feed_favorites_only = !s.feed_favorites_only,
    ) {
        views = views.child(chips);
    }
    // The type menu: every type toggles, and "All types" clears them.
    views = views.child(
        row()
            .key("feed-type-menu")
            .role("button")
            .label(crate::i18n::display("view.feed.columns.types"))
            .focusable(true)
            .h(28.0)
            .px(space::S2)
            .items_center()
            .gap(space::S1)
            .radius(radius::MD)
            .fill(p.theme.card)
            .border(1.0, p.theme.card_border)
            .on_press(|s: &mut State| {
                s.feed_filters = if s.feed_filters.is_empty() {
                    FEED_FILTER_TYPES
                        .iter()
                        .map(|(value, _)| (*value).to_owned())
                        .collect()
                } else {
                    Vec::new()
                };
            })
            .child(
                text(crate::i18n::display("view.feed.columns.types"))
                    .font(type_::LABEL)
                    .color(p.theme.text),
            ),
    );
    // `PageToolbar` holds several rows, so the search box and the date range
    // sit on their own line rather than overflowing the first one.
    crate::page_scaffold::toolbar("feed-toolbar")
        .child(
            crate::page_scaffold::toolbar_row("feed-toolbar-row-a")
                .child(views)
                .child(spacer()),
        )
        .child(
            crate::page_scaffold::toolbar_row("feed-toolbar-row-b")
                .child(crate::feedsearch::box_(
                    s,
                    p,
                    &crate::feedrows::roster(s),
                    &s.feed_scope,
                    |s: &mut State, ids: &[String]| s.feed_scope = ids.to_vec(),
                ))
                .child(tc::date_range(
                    "feed-date-range",
                    p,
                    "view.feed.date_range",
                    &s.feed_date_from,
                    &s.feed_date_to,
                ))
                .child(spacer())
                .child(tc::actions("feed-toolbar-actions").child(tc::column_menu(
                    "feed-columns",
                    p,
                    s.table_hidden_columns.len(),
                    |s: &mut State| s.table_columns_open = !s.table_columns_open,
                ))),
        )

}

