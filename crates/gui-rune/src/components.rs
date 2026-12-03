//! Reusable widgets, mirroring the component library the web build uses.
//!
//! Each function returns a Rune element, so a page composes them exactly as the
//! React pages compose `DataTable`, `Card`, `Switch`, `StatusDot` and friends.
//! The class names carried by the ports in [`crate::datatable`],
//! [`crate::presence`] and [`crate::trust`] are what the widgets render with.

use rune::tok::{radius, space, type_};
use rune::{El, col, el, row, text};

use crate::datatable;
use crate::presence::Status;
use crate::theme::Palette;

/// A surface card, the equivalent of the shadcn `Card`.
#[must_use]
pub fn card(p: &Palette, key: &str, title: &str, subtitle: &str) -> El {
    let mut body = col()
        .key(key)
        .w_full()
        .padding(space::S3)
        .gap(space::S1)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(text(title.to_owned()).font(type_::BODY).color(p.theme.text));
    if !subtitle.is_empty() {
        body = body.child(
            text(subtitle.to_owned())
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    body
}

/// A section heading, the `SectionHeader` the settings tabs use.
#[must_use]
pub fn section_header(p: &Palette, key: &str, label: &str) -> El {
    el()
        .key(key)
        .w_full()
        .pt(space::S2)
        .child(
            text(label.to_owned())
                .font(type_::SECTION)
                .color(p.theme.text_secondary),
        )
}

/// The shadcn `Switch`, with its disabled state.
#[must_use]
pub fn switch(p: &Palette, key: &str, label: &str, on: bool, enabled: bool) -> El {
    el()
        .key(key)
        .role("switch")
        .label(label.to_owned())
        .checked(on)
        .focusable(enabled)
        .size(38.0, 22.0)
        .radius(11.0)
        .fill(if on { p.accent } else { p.theme.control_off })
        .child(
            el()
                .key(format!("{key}-knob"))
                .size(18.0, 18.0)
                .radius(9.0)
                .fill(p.theme.knob)
                .absolute(if on { 18.0 } else { 2.0 }, 2.0),
        )
}

/// A settings row: title, description and a trailing control.
#[must_use]
pub fn setting_row(p: &Palette, key: &str, title: &str, description: &str, control: El) -> El {
    row()
        .key(key)
        .w_full()
        .padding(space::S3)
        .items_center()
        .justify_between()
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            col()
                .gap(2.0)
                .child(text(title.to_owned()).font(type_::BODY).color(p.theme.text))
                .child(
                    text(description.to_owned())
                        .font(type_::LABEL)
                        .color(p.theme.text_secondary),
                ),
        )
        .child(control)
}

/// A pill badge, the `x-tag` chip the trust colours style.
#[must_use]
pub fn tag(p: &Palette, key: &str, label: &str, colour: &str) -> El {
    el()
        .key(key)
        .padding(2.0)
        .radius(radius::SM)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            text(format!("{label} {colour}"))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
}

/// The presence dot, sized and coloured by the ported status classes.
#[must_use]
pub fn status_dot(p: &Palette, key: &str, status: Status) -> El {
    el()
        .key(key)
        .role("img")
        .label(status.label_fallback().to_owned())
        .size(10.0, 10.0)
        .radius(5.0)
        .fill(match status {
            Status::Active => p.accent,
            Status::JoinMe => p.theme.knob,
            Status::AskMe => p.theme.control_off,
            Status::Busy => p.theme.control_off,
            Status::Offline => p.theme.separator,
        })
}

/// The empty state a table shows, with `DATA_TABLE_EMPTY_VALUE`. It is the
/// same `Empty` box the page-level state draws — dashed, `p-6`, `rounded-xl` —
/// at the `table` variant's minimum height.
#[must_use]
pub fn empty_state(p: &Palette, key: &str, message: &str) -> El {
    let label = if message.is_empty() {
        datatable::EMPTY_VALUE
    } else {
        message
    };
    el()
        .key(key)
        .w_full()
        .min_h(crate::page_scaffold::EmptyVariant::Table.min_height())
        .padding(space::S6)
        .center()
        .radius(radius::LG)
        .border(1.0, p.theme.card_border)
        .border_dash(4.0, 4.0)
        .child(
            text(label.to_owned())
                .font(rune::TextStyle::new(14.0, 400.0))
                .color(p.theme.text_secondary),
        )
}

/// One cell of a [`table`] row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub column: String,
    pub text: String,
    /// Right-align and tabular figures, the numeric cell class.
    pub numeric: bool,
}

/// The data a table draws.
#[derive(Debug, Clone, Default)]
pub struct TableData {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
    /// The row the table highlights, as the moderation table highlights a row.
    pub selected: Option<usize>,
    /// The columns whose header is a sort button.
    pub sortable: Vec<String>,
    /// The column currently sorted, and its direction.
    pub sorted_by: Option<(String, bool)>,
    /// What a sortable header's press does; without it the header only draws.
    /// A function pointer keeps the struct comparable and cloneable.
    pub on_sort: Option<fn(&mut crate::State, &str)>,
    /// What a row's press does, as `row.getCanExpand()` makes a feed row
    /// clickable. Without it the rows are inert.
    pub on_row_press: Option<fn(&mut crate::State, usize)>,
}

impl TableData {
    /// Whether `column`'s header offers the sort button.
    #[must_use]
    pub fn is_sortable(&self, column: &str) -> bool {
        self.sortable.iter().any(|name| name == column)
    }

    /// The direction `column` is sorted with, if it is the sorted column.
    #[must_use]
    pub fn direction(&self, column: &str) -> Option<bool> {
        self.sorted_by
            .as_ref()
            .filter(|(name, _)| name == column)
            .map(|(_, descending)| *descending)
    }
}

/// `DataTableSortButton`'s glyph: ascending, descending, or unsorted.
#[must_use]
pub fn sort_glyph(descending: Option<bool>) -> &'static str {
    match descending {
        Some(true) => "v",
        Some(false) => "^",
        None => "=",
    }
}

/// `nextSortDirection`: unsorted goes to the first direction, and the third
/// press clears the sort again unless the column prefers descending first.
#[must_use]
pub fn next_sort_direction(direction: Option<bool>, desc_first: bool) -> Option<bool> {
    match (direction, desc_first) {
        (None, true) => Some(true),
        (None, false) => Some(false),
        (Some(false), false) => Some(true),
        (Some(true), true) => Some(false),
        _ => None,
    }
}

/// A table: a header row of column labels and one row per record.
///
/// The column order, visibility and sizing all come from the ported
/// [`crate::tablelayout`] helpers, and the heights and paddings from the
/// `--vrcx-0-table-*` metrics in [`crate::theme::TableMetrics`], so a persisted
/// layout and a compact table render exactly as they do in the web build.
#[must_use]
pub fn table(
    p: &Palette,
    key: &str,
    data: &TableData,
    visible: &[String],
    empty: &str,
) -> El {
    table_sized(p, key, data, visible, empty, crate::theme::TableMetrics::of(false))
}

/// The same table at an explicit size, which is what `is-compact-table` picks.
#[must_use]
pub fn table_sized(
    p: &Palette,
    key: &str,
    data: &TableData,
    visible: &[String],
    empty: &str,
    metrics: crate::theme::TableMetrics,
) -> El {
    if data.rows.is_empty() {
        return empty_state(p, &format!("{key}-empty"), empty);
    }
    let columns: Vec<&String> = data
        .columns
        .iter()
        .filter(|name| visible.is_empty() || visible.contains(name))
        .collect();

    let mut header = row()
        .key(format!("{key}-header"))
        .w_full()
        .h(metrics.header_height)
        .items_center()
        .border(1.0, p.theme.separator);
    for column in &columns {
        let descending = data.direction(column);
        let mut head = row()
            .key(format!("{key}-head-{column}"))
            .grow(1.0)
            .h_full()
            .min_h(0.0)
            .px(metrics.cell_padding_inline)
            .items_center()
            .gap(4.0);
        if data.is_sortable(column) {
            head = head
                .role("button")
                .label(crate::i18n::display(column))
                .checked(descending.is_some())
                .focusable(true)
                .on_press({
                    let on_sort = data.on_sort;
                    let column = (*column).clone();
                    move |s: &mut crate::State| {
                        if let Some(on_sort) = on_sort {
                            on_sort(s, &column);
                        }
                    }
                })
                .child(
                    text(crate::i18n::display(column))
                        .key(format!("{key}-head-label-{column}"))
                        .font(type_::SECTION)
                        .color(if descending.is_some() {
                            p.theme.text
                        } else {
                            p.theme.text_secondary
                        }),
                )
                .child(
                    text(sort_glyph(descending).to_owned())
                        .key(format!("{key}-head-sort-{column}"))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                );
        } else {
            head = head.child(
                text(crate::i18n::display(column))
                    .font(type_::SECTION)
                    .color(p.theme.text_secondary),
            );
        }
        header = header.child(head);
    }

    let mut body = col().w_full().gap(0.0);
    for (index, cells) in data.rows.iter().enumerate() {
        let selected = data.selected == Some(index);
        let mut line = row()
            .key(format!("{key}-row-{index}"))
            .role("row")
            .w_full()
            .h(metrics.row_height)
            .items_center()
            .fill(if selected { p.theme.hover } else { p.theme.card })
            .border(1.0, p.theme.separator);
        if let Some(on_row_press) = data.on_row_press {
            // The index is the page-relative one, so the page maps it back to
            // the record it drew there.
            line = line.on_press(move |s: &mut crate::State| on_row_press(s, index));
        }
        for column in &columns {
            let cell = cells.iter().find(|cell| &cell.column == *column);
            let value = cell.map_or("", |cell| cell.text.as_str());
            let numeric = cell.is_some_and(|cell| cell.numeric);
            line = line.child(
                el()
                    .key(format!("{key}-cell-{index}-{column}"))
                    .grow(1.0)
                    .min_h(0.0)
                    .px(metrics.cell_padding_inline)
                    .child(
                        text(if value.is_empty() {
                            crate::datatable::EMPTY_VALUE.to_owned()
                        } else {
                            value.to_owned()
                        })
                        .font(if numeric {
                            type_::MONO_CAPTION
                        } else {
                            type_::LABEL
                        })
                        .color(if numeric {
                            p.theme.text_secondary
                        } else {
                            p.theme.text
                        }),
                    ),
            );
        }
        body = body.child(line);
    }

    col()
        .key(key)
        .w_full()
        .gap(0.0)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(header)
        .child(body)
}

#[cfg(test)]
#[path = "components_tests.rs"]
mod tests;
