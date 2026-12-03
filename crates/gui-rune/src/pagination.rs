//! `DataTablePagination`, ported from `DataTableView.tsx`.
//!
//! The bar under a table: the row count, the rows-per-page picker, and the
//! previous/next buttons. `usePaginationKeyboardShortcuts` turns the bare arrow
//! keys into page steps while the bar is on screen, so those are wired through
//! the same state the buttons write.

use rune::tok::{radius, space, type_};
use rune::{El, el, row, text};

use crate::theme::Palette;

/// The page sizes the picker offers, from the pages that pass `pageSizes`.
pub const PAGE_SIZES: [usize; 4] = [25, 50, 100, 200];

/// `table.pagination.rows_per_page`.
pub const ROWS_PER_PAGE: &str = "table.pagination.rows_per_page";
/// `table.pagination.previous`.
pub const PREVIOUS: &str = "table.pagination.previous";
/// `table.pagination.next`.
pub const NEXT: &str = "table.pagination.next";

/// The paging state a table keeps, and the parts `DataTablePagination` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pagination {
    /// `pageIndex`, zero based, as TanStack stores it.
    pub page_index: usize,
    /// `pageSize`.
    pub page_size: usize,
    /// The total number of rows across every page.
    pub row_count: usize,
}

impl Default for Pagination {
    fn default() -> Self {
        Self {
            page_index: 0,
            page_size: PAGE_SIZES[0],
            row_count: 0,
        }
    }
}

impl Pagination {
    /// `table.getPageCount()`, never below one as the bar clamps it.
    #[must_use]
    pub fn page_count(&self) -> usize {
        if self.row_count == 0 {
            return 1;
        }
        self.row_count.div_ceil(self.page_size.max(1))
    }

    /// `table.getCanPreviousPage()`.
    #[must_use]
    pub fn can_previous(&self) -> bool {
        self.page_index > 0
    }

    /// `table.getCanNextPage()`.
    #[must_use]
    pub fn can_next(&self) -> bool {
        self.page_index + 1 < self.page_count()
    }

    /// `table.previousPage()`, clamped at the first page.
    pub fn previous(&mut self) {
        if self.can_previous() {
            self.page_index -= 1;
        }
    }

    /// `table.nextPage()`, clamped at the last page.
    pub fn next(&mut self) {
        if self.can_next() {
            self.page_index += 1;
        }
    }

    /// The page a new size lands on: TanStack resets to the first page when the
    /// page size changes, which is what the picker's handler does.
    pub fn set_page_size(&mut self, size: usize) {
        if size == 0 || size == self.page_size {
            return;
        }
        self.page_size = size;
        self.page_index = 0;
    }

    /// The `1–50 of 240` summary the bar shows on the left.
    #[must_use]
    pub fn summary(&self) -> String {
        if self.row_count == 0 {
            return "0".to_owned();
        }
        let first = self.page_index * self.page_size + 1;
        let last = ((self.page_index + 1) * self.page_size).min(self.row_count);
        format!("{first}–{last} of {}", self.row_count)
    }
}

/// The bar itself. `page_sizes` empty hides the picker, as the component's
/// `pageSizeSelectVisible` guard does.
#[must_use]
pub fn bar(
    p: &Palette,
    key: &str,
    page: &Pagination,
    page_sizes: &[usize],
    on_previous: fn(&mut crate::State),
    on_next: fn(&mut crate::State),
    on_size: fn(&mut crate::State, usize),
) -> El {
    let mut bar = row()
        .key(key)
        .w_full()
        .items_center()
        .gap(space::S2)
        .child(
            text(page.summary())
                .key(format!("{key}-summary"))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        );
    let sizes: Vec<usize> = page_sizes.iter().copied().filter(|size| *size > 0).collect();
    if !sizes.is_empty() {
        bar = bar.child(
            row()
                .key(format!("{key}-page-size"))
                .items_center()
                .gap(space::S2)
                .child(
                    text(crate::i18n::display(ROWS_PER_PAGE))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                )
                .child(
                    text(page.page_size.to_string())
                        .key(format!("{key}-page-size-value"))
                        .role("button")
                        .label(ROWS_PER_PAGE.to_owned())
                        .focusable(true)
                        .w(80.0)
                        .h(24.0)
                        .center()
                        .radius(radius::SM)
                        .fill(p.theme.card)
                        .border(1.0, p.theme.card_border)
                        .color(p.theme.text)
                        // The picker steps to the next offered size and wraps,
                        // which is what its menu does one item at a time.
                        .on_press(move |s: &mut crate::State| {
                            let size = s.feed_pagination.page_size;
                            let index = sizes.iter().position(|entry| *entry == size).unwrap_or(0);
                            on_size(s, sizes[(index + 1) % sizes.len()]);
                        }),
                ),
        );
    }
    bar.child(el().key(format!("{key}-spacer")).grow(1.0))
        .child(step(
            p,
            &format!("{key}-previous"),
            "<",
            PREVIOUS,
            page.can_previous(),
            on_previous,
        ))
        .child(
            text(format!("{} / {}", page.page_index + 1, page.page_count()))
                .key(format!("{key}-page"))
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
        .child(step(
            p,
            &format!("{key}-next"),
            ">",
            NEXT,
            page.can_next(),
            on_next,
        ))
}

/// One previous/next button; a disabled one still draws, as the shadcn button
/// keeps its box and only drops the handler.
fn step(
    p: &Palette,
    key: &str,
    glyph: &str,
    label: &str,
    enabled: bool,
    on_press: fn(&mut crate::State),
) -> El {
    let mut button = el()
        .key(key)
        .role("button")
        .label(label.to_owned())
        .focusable(enabled)
        .size(24.0, 24.0)
        .center()
        .radius(radius::SM)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border);
    if enabled {
        button = button.on_press(on_press);
    }
    button.child(
        text(glyph.to_owned())
            .font(type_::MONO_CAPTION)
            .color(if enabled {
                p.theme.text
            } else {
                p.theme.text_secondary
            }),
    )
}

/// `usePaginationKeyboardShortcuts`: a bare left/right arrow steps a page while
/// the table is focused, and a chord is left to the global handler.
#[must_use]
pub fn arrow_target(key: &rune::Key) -> Option<bool> {
    match key {
        rune::Key::Left => Some(false),
        rune::Key::Right => Some(true),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    #[test]
    fn the_page_count_never_drops_below_one() {
        let empty = Pagination::default();
        assert_eq!(empty.page_count(), 1);
        assert!(!empty.can_previous());
        assert!(!empty.can_next());
        assert_eq!(empty.summary(), "0");
    }

    #[test]
    fn paging_clamps_at_both_ends() {
        let mut page = Pagination {
            page_index: 0,
            page_size: 25,
            row_count: 30,
        };
        assert_eq!(page.page_count(), 2);
        assert!(!page.can_previous());
        assert!(page.can_next());
        page.next();
        assert_eq!(page.page_index, 1);
        assert!(!page.can_next());
        page.next();
        assert_eq!(page.page_index, 1);
        page.previous();
        page.previous();
        assert_eq!(page.page_index, 0);
    }

    #[test]
    fn a_new_page_size_returns_to_the_first_page() {
        let mut page = Pagination {
            page_index: 2,
            page_size: 25,
            row_count: 300,
        };
        page.set_page_size(50);
        assert_eq!(page.page_index, 0);
        assert_eq!(page.page_size, 50);
        // A zero size is refused, and so is the size already chosen.
        page.set_page_size(0);
        assert_eq!(page.page_size, 50);
        page.page_index = 3;
        page.set_page_size(50);
        assert_eq!(page.page_index, 3);
    }

    #[test]
    fn the_summary_reads_the_visible_window() {
        let page = Pagination {
            page_index: 1,
            page_size: 25,
            row_count: 30,
        };
        assert_eq!(page.summary(), "26–30 of 30");
        let last = Pagination {
            page_index: 0,
            page_size: 25,
            row_count: 25,
        };
        assert_eq!(last.summary(), "1–25 of 25");
    }

    #[test]
    fn arrows_are_the_only_keys_pagination_claims() {
        assert_eq!(arrow_target(&rune::Key::Left), Some(false));
        assert_eq!(arrow_target(&rune::Key::Right), Some(true));
        assert_eq!(arrow_target(&rune::Key::Text("a".to_owned())), None);
    }

    #[test]
    fn the_bar_builds_with_and_without_the_size_picker() {
        let p = theme::palette(true);
        let page = Pagination {
            page_index: 0,
            page_size: 50,
            row_count: 120,
        };
        let noop = |_: &mut crate::State| {};
        let sized = |s: &mut crate::State, size: usize| s.feed_pagination.set_page_size(size);

        let _ = bar(&p, "feed-pagination", &page, &PAGE_SIZES, noop, noop, sized);
        let _ = bar(&p, "feed-pagination", &page, &[], noop, noop, sized);
        let _ = bar(&p, "feed-pagination", &Pagination::default(), &[0], noop, noop, sized);
    }
}