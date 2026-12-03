//! `FeedColumnsMode`, ported from `src/features/feed/columns/FeedColumnsMode.tsx`
//! and `FeedColumnPane.tsx`.
//!
//! The columns view is the feed split into one scrolling pane per saved column:
//! each pane has its own title, its own filtered rows and its own density, and
//! the panes sit side by side in a horizontal scroll.

use rune::tok::{radius, space, type_};
use rune::{El, ScrollSpec, col, el, row, spacer, text};

use crate::feedcolumns::{Column, Density};
use crate::state::State;
use crate::theme::Palette;

/// The rows one column shows: every entry whose type the column names.
#[must_use]
pub fn rows_for<'a>(s: &'a State, column: &Column) -> Vec<&'a crate::state::EntryRow> {
    s.feed_rows
        .iter()
        .filter(|entry| column.config.feed_types.iter().any(|kind| kind == &entry.kind))
        .collect()
}

/// The density the panes draw with, from `getFeedColumnDensityConfig`.
#[must_use]
pub fn density_of(s: &State) -> Density {
    Density::sanitize(Some(s.feed_column_density.as_str()))
}

/// The whole columns view.
#[must_use]
pub fn columns(s: &State, p: &Palette) -> El {
    let density = density_of(s).config();
    let columns = if s.feed_columns.is_empty() {
        crate::feedcolumns::default_config()
    } else {
        s.feed_columns.clone()
    };
    let mut strip = row().key("feed-columns-view").w_full().gap(space::S2);
    for column in &columns {
        // A pane is a title strip over a fixed-width scrolling body.
        strip = strip.child(
            col()
                .key(format!("feed-column-{}", column.id))
                .w(column.width as f32)
                .h_full()
                .min_h(0.0)
                .gap(space::S1)
                .child(
                    row()
                        .key(format!("feed-column-{}-title", column.id))
                        .w_full()
                        .h(28.0)
                        .px(space::S2)
                        .items_center()
                        .gap(space::S1)
                        .border(1.0, p.theme.separator)
                        .child(
                            text(column.title.clone())
                                .font(type_::SECTION)
                                .color(p.theme.text),
                        )
                        .child(spacer())
                        .child(
                            text(rows_for(s, column).len().to_string())
                                .key(format!("feed-column-{}-count", column.id))
                                .font(type_::MONO_CAPTION)
                                .color(p.theme.text_secondary),
                        ),
                )
                .child(
                    el()
                        .key(format!("feed-column-{}-body", column.id))
                        .w_full()
                        .h_full()
                        .min_h(0.0)
                        .grow(1.0)
                        .scroll(ScrollSpec::default())
                        .child(pane(s, p, column, density.row_height, density.show_avatar)),
                ),
        );
    }
    el()
        .key("feed-columns-scroll")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(strip)
}

/// One column's rows, `FeedColumnItem` per entry.
fn pane(s: &State, p: &Palette, column: &Column, row_height: f32, show_avatar: bool) -> El {
    let mut body = col().key(format!("feed-column-{}-rows", column.id)).w_full().gap(0.0);
    for (index, entry) in rows_for(s, column).into_iter().enumerate() {
        let mut line = row()
            .key(format!("feed-column-{}-item-{}", column.id, index))
            .w_full()
            .h(row_height)
            .items_center()
            .gap(space::S1)
            .px(space::S2)
            .border(1.0, p.theme.separator);
        if show_avatar {
            line = line.child(
                el()
                    .key(format!("feed-column-{}-avatar-{}", column.id, index))
                    .size(32.0, 32.0)
                    .radius(radius::MD)
                    .fill(p.theme.control_off),
            );
        }
        // The type hint sits in front of the text, as `FeedColumnTypeHint` puts
        // it, so a pane reading several types stays readable.
        line = line
            .child(
                col()
                    .key(format!("feed-column-{}-text-{}", column.id, index))
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(2.0)
                    .child(
                        text(entry.primary.clone())
                            .font(type_::LABEL)
                            .color(p.theme.text),
                    )
                    .child(
                        text(entry.secondary.clone())
                            .font(type_::MONO_CAPTION)
                            .color(p.theme.text_secondary),
                    ),
            )
            .child(
                text(entry.meta.clone())
                    .key(format!("feed-column-{}-time-{}", column.id, index))
                    .font(type_::MONO_CAPTION)
                    .color(p.theme.text_secondary),
            );
        body = body.child(line);
    }
    body
}

#[cfg(test)]
#[path = "feedcolumnsview_tests.rs"]
mod tests;
