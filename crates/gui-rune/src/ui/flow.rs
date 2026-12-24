//! Filling a wide window: lists and blocks flow into as many columns as fit.

use std::borrow::Cow;

use rune::{El, col, el, row};

use crate::state::State;

const GAP: f32 = 8.0;

/// How many columns at least `least` wide fit into `width`.
#[must_use]
pub fn across(width: f32, least: f32) -> usize {
    (((width + GAP) / (least + GAP)) as usize).max(1)
}

/// The items that share one line of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub from: usize,
    pub to: usize,
    /// A heading or a foot: alone, over all the columns.
    pub whole: bool,
}

/// Deals `count` items into lines, left to right and then down.
#[must_use]
pub fn lines(count: usize, columns: usize, whole: impl Fn(usize) -> bool) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(count / columns.max(1) + 8);
    for at in 0..count {
        let alone = whole(at);
        match out.last_mut() {
            Some(line) if !alone && !line.whole && at - line.from < columns => line.to = at + 1,
            _ => out.push(Line { from: at, to: at + 1, whole: alone }),
        }
    }
    out
}

/// One line drawn: its items side by side, equally wide on every line.
#[must_use]
pub fn line(line: Line, columns: usize, mut cell: impl FnMut(usize) -> El) -> El {
    if line.whole || columns < 2 {
        return cell(line.from);
    }
    let blank = columns.saturating_sub(line.to - line.from);
    row()
        .w_full()
        .gap(GAP)
        .items_start()
        .children((line.from..line.to).map(|at| col().grow(1.0).w(0.0).min_w(0.0).child(cell(at))))
        .children((0..blank).map(|_| el().grow(1.0).w(0.0)))
}

/// [`super::rows`] in columns at least `least` wide. `whole` says which items are
/// headings.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn flow(
    s: &State,
    key: &str,
    least: f32,
    count: usize,
    height: f32,
    whole: impl Fn(usize) -> bool,
    row_key: impl for<'a> Fn(&'a State, usize) -> Cow<'a, str> + 'static,
    build: impl Fn(&State, usize) -> El + 'static,
) -> El {
    let columns = across(crate::shell::page_width(s) - 16.0, least);
    let found = std::rc::Rc::new(lines(count, columns, whole));
    let (total, keys) = (found.len(), std::rc::Rc::clone(&found));
    super::rows(
        key,
        total,
        height,
        move |s, at| keys.get(at).map_or(Cow::Borrowed("gone"), |line| row_key(s, line.from)),
        move |s, at| found.get(at).map_or_else(el, |it| line(*it, columns, |item| build(s, item))),
    )
}

/// Like [`flow`], but skips rebuilding visible virtual rows while `version` and
/// the computed column count are unchanged.
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn flow_versioned(
    s: &State,
    key: &str,
    least: f32,
    count: usize,
    height: f32,
    version: impl std::hash::Hash,
    whole: impl Fn(usize) -> bool,
    row_key: impl for<'a> Fn(&'a State, usize) -> Cow<'a, str> + 'static,
    build: impl Fn(&State, usize) -> El + 'static,
) -> El {
    let columns = across(crate::shell::page_width(s) - 16.0, least);
    let found = std::rc::Rc::new(lines(count, columns, whole));
    let (total, keys) = (found.len(), std::rc::Rc::clone(&found));
    super::rows_versioned(
        key,
        total,
        height,
        (columns, version),
        move |s, at| keys.get(at).map_or(Cow::Borrowed("gone"), |line| row_key(s, line.from)),
        move |s, at| found.get(at).map_or_else(el, |it| line(*it, columns, |item| build(s, item))),
    )
}

/// Cells dealt left to right into as many equal columns as fit.
#[must_use]
pub fn tiles(width: f32, least: f32, cells: Vec<El>) -> El {
    let columns = across(width, least);
    let found = lines(cells.len(), columns, |_| false);
    let mut cells = cells.into_iter();
    let drawn: Vec<El> = found
        .into_iter()
        .map(|each| line(each, columns, |_| cells.next().unwrap_or_else(el)))
        .collect();
    col().w_full().gap(GAP).children(drawn)
}

/// The rows of a detail: in columns at least `least` wide on a full page, one
/// under the other in the dock.
#[must_use]
pub fn spread(s: &State, least: f32, cells: Vec<El>) -> El {
    let width = crate::shell::detail_width(s);
    if width >= 720.0 {
        return tiles(width - 48.0, least, cells);
    }
    col().w_full().gap(2.0).children(cells)
}

/// The search field of a detail and its other controls: on one line on a full
/// page, on two in the dock.
#[must_use]
pub fn search_line(s: &State, search: El, controls: El) -> El {
    if crate::shell::detail_width(s) > 900.0 {
        return row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(col().w(320.0).child(search))
            .child(controls.grow(1.0).w(0.0));
    }
    col().w_full().gap(8.0).child(search).child(controls)
}

/// Blocks side by side in columns at least `least` wide, in reading order down
/// each column. The number beside a block is roughly how tall it is.
#[must_use]
pub fn columns(width: f32, least: f32, blocks: Vec<(f32, El)>) -> El {
    let count = across(width, least).min(blocks.len()).max(1);
    let total: f32 = blocks.iter().map(|(tall, _)| tall).sum();
    let mut sides: Vec<Vec<El>> = (0..count).map(|_| Vec::new()).collect();
    let mut done = 0.0;
    for (tall, block) in blocks {
        // A block goes where its middle falls when all are laid end to end.
        let at = ((done + tall / 2.0) / total.max(1.0) * count as f32) as usize;
        sides[at.min(count - 1)].push(block);
        done += tall;
    }
    row().w_full().gap(24.0).items_start().children(
        sides
            .into_iter()
            .filter(|side| !side.is_empty())
            .map(|side| col().grow(1.0).w(0.0).min_w(0.0).max_w(least * 1.6).children(side)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_columns_as_fit_and_never_none() {
        assert_eq!(across(0.0, 300.0), 1);
        assert_eq!(across(1000.0, 560.0), 1);
        assert_eq!(across(1128.0, 560.0), 2);
        assert_eq!(across(3000.0, 300.0), 9);
    }

    #[test]
    fn a_heading_stands_alone_and_no_item_is_lost() {
        let headings = [0, 4];
        let found = lines(8, 2, |at| headings.contains(&at));
        let spans: Vec<_> = found.iter().map(|it| (it.from, it.to)).collect();
        assert_eq!(spans, [(0, 1), (1, 3), (3, 4), (4, 5), (5, 7), (7, 8)]);
    }
}
