//! The layout of a `rune-kit` table: its state, when it is read and written,
//! and what its headers do.

use std::fmt;
use std::time::Duration;

use rune::PointerPress;
use rune_kit::{SortDir, Table, TableState};

use super::{Format, Layout};
use crate::state::State;

/// Long enough for a drag to settle, short enough to beat a quit.
const SAVE_DELAY: Duration = Duration::from_millis(300);
/// The name the delayed save goes by in the backend's call list.
pub const SAVE_DELAY_CALL: &str = "table_layout_save_delay";

/// A `rune-kit` table whose layout is remembered.
pub trait Persisted: Copy + Send + 'static {
    /// Prefixes the table's element and menu keys.
    fn name(self) -> &'static str;
    /// The storage key.
    fn storage(self) -> String;
    fn format(self) -> &'static Format;
    fn label(self, id: &str) -> String;
    /// What sorting by a column is called away from its header.
    fn sort_label(self, id: &str) -> String {
        self.label(id)
    }
    fn kept(self, s: &State) -> &Kept<Self>;
    fn kept_mut(self, s: &mut State) -> &mut Kept<Self>;
    /// The sort changed: put the rows in the new order.
    fn resorted(self, _: &mut State) {}
    /// The menu changed something.
    fn edited(self, _: &mut State) {}
    fn table_key(self) -> String {
        format!("{}-table", self.name())
    }
    /// A third press on a header clears the sort.
    fn cycles(self) -> bool {
        false
    }
    /// Whether this column sorts at the moment.
    fn sorts(self, _: &State, id: &str) -> bool {
        self.format().sortable.contains(&id)
    }
    fn delay_call(self) -> &'static str {
        SAVE_DELAY_CALL
    }
}

pub struct Kept<T> {
    pub table: TableState,
    pub locked: bool,
    pub header_menu: Option<(String, PointerPress)>,
    /// The layout as last read or written; empty until it has been read.
    saved: String,
    /// A delayed save is on its way.
    pending: bool,
    last_sort: Option<(String, bool)>,
    of: T,
}

impl<T: Persisted> Kept<T> {
    #[must_use]
    pub fn new(of: T) -> Self {
        let mut kept = Self {
            table: TableState::new().key(of.table_key()),
            locked: false,
            header_menu: None,
            saved: String::new(),
            pending: false,
            last_sort: None,
            of,
        };
        kept.put(&Layout::fresh(of.format()));
        kept
    }

    /// What is on screen now.
    #[must_use]
    pub fn layout(&self) -> Layout {
        let mut layout = read(&self.table, self.of.format());
        layout.locked = self.locked;
        layout
    }

    pub fn put(&mut self, layout: &Layout) {
        put(&mut self.table, self.of.format(), layout);
        self.locked = layout.locked;
        self.last_sort.clone_from(&layout.sort);
    }

    fn encode(&self) -> String {
        self.layout().write(self.of.format(), None)
    }

    /// Takes the layout on screen as the stored one.
    pub fn mark_read(&mut self) {
        self.saved = self.encode();
    }
}

impl<T: Persisted + Default> Default for Kept<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

// `rune-kit`'s table state can be neither cloned nor printed.
impl<T: Persisted> Clone for Kept<T> {
    fn clone(&self) -> Self {
        let mut copy = Self::new(self.of);
        copy.put(&self.layout());
        copy.saved.clone_from(&self.saved);
        copy.last_sort.clone_from(&self.last_sort);
        copy
    }
}

impl<T> fmt::Debug for Kept<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Kept")
    }
}

/// The layout a table's state holds; the order lock lives beside it.
#[must_use]
pub fn read(table: &TableState, format: &Format) -> Layout {
    let columns = format.columns.iter().copied();
    Layout {
        order: table.column_order().to_vec(),
        hidden: columns.clone().filter(|id| table.is_column_hidden(id)).map(str::to_owned).collect(),
        widths: columns
            .filter_map(|id| table.column_width(id).map(|width| (id.to_owned(), width)))
            .collect(),
        sort: table.sort().map(|(id, dir)| (id.to_owned(), dir == SortDir::Descending)),
        locked: false,
        page_size: 0,
    }
}

pub fn put(table: &mut TableState, format: &Format, layout: &Layout) {
    if layout.order.is_empty() {
        table.reset_column_order();
    } else {
        table.set_column_order(layout.whole_order(format));
    }
    for id in format.columns.iter().copied() {
        table.set_column_hidden(id, layout.is_hidden(id));
        match layout.width(id) {
            Some(width) => table.set_column_width(id, width),
            None => table.reset_column_width(id),
        }
    }
    match &layout.sort {
        Some((id, desc)) => {
            let dir = if *desc { SortDir::Descending } else { SortDir::Ascending };
            table.set_sort(id.as_str(), dir);
        }
        None => table.clear_sort(),
    }
}

/// Takes the stored entry the first time it arrives.
pub fn apply<T: Persisted>(of: T, s: &mut State, raw: Option<&str>) {
    let kept = of.kept_mut(s);
    if !kept.saved.is_empty() {
        return;
    }
    kept.put(&Layout::parse(of.format(), raw));
    kept.mark_read();
    of.resorted(s);
}

/// Writes the layout if it changed. Nothing is written before it was read.
pub fn save<T: Persisted>(of: T, s: &mut State) {
    let kept = of.kept_mut(s);
    if kept.saved.is_empty() {
        return;
    }
    let now = kept.encode();
    if now == kept.saved {
        return;
    }
    kept.saved.clone_from(&now);
    let layout = kept.layout();
    let (key, format) = (of.storage(), of.format());
    s.backend.blocking(
        "storage_set",
        move |host| {
            let value = if format.merge {
                layout.write(format, host.storage_get(&key).as_deref())
            } else {
                now
            };
            host.storage_set(key, value);
            host.storage_flush().map_err(|error| error.to_string())
        },
        |s, result: Result<(), String>, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

/// Writes the layout a moment from now. Dragging a column edge has no callback
/// of its own, but every change to it goes through the table's state.
pub fn save_soon<T: Persisted>(of: T, s: &mut State) {
    let kept = of.kept_mut(s);
    if kept.pending || kept.saved.is_empty() {
        return;
    }
    kept.pending = true;
    s.backend.call(
        of.delay_call(),
        |_| async {
            tokio::time::sleep(SAVE_DELAY).await;
            Ok::<_, String>(())
        },
        move |s, _, _| {
            of.kept_mut(s).pending = false;
            save(of, s);
        },
    );
}

/// A table over `of`'s state, with sorting, column dragging, the header's
/// right click and saving wired.
pub fn table<T: Persisted>(
    of: T,
    s: &State,
    len: impl Fn(&State) -> usize + 'static,
    row_id: impl Fn(&State, usize) -> String + 'static,
) -> Table<State> {
    let table = Table::new(
        move |s: &State| &of.kept(s).table,
        move |s: &mut State| {
            save_soon(of, s);
            &mut of.kept_mut(s).table
        },
        len,
        move |s: &State, i| row_id(s, i).into(),
    )
    .scroll_wide(true)
    .virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL)
    .on_sort(move |s: &mut State, _, _, _| pressed(of, s))
    .on_header_secondary_press(move |s: &mut State, id, press, _| {
        of.kept_mut(s).header_menu = Some((id.to_owned(), press));
    });
    if of.kept(s).locked {
        table
    } else {
        table.on_reorder(move |s: &mut State, _, _, _| reordered(of, s))
    }
}

/// A header was pressed.
pub fn pressed<T: Persisted>(of: T, s: &mut State) {
    let kept = of.kept_mut(s);
    let now = kept.layout().sort;
    let third = matches!(
        (&kept.last_sort, &now),
        (Some((was, true)), Some((is, false))) if was == is
    );
    if of.cycles() && third {
        kept.table.clear_sort();
    }
    kept.last_sort = kept.layout().sort;
    of.resorted(s);
    save(of, s);
}

/// Keeps the pinned columns at the edges after a header was dragged.
fn reordered<T: Persisted>(of: T, s: &mut State) {
    let kept = of.kept_mut(s);
    let mut layout = kept.layout();
    if of.format().complete_order {
        layout.order = layout.whole_order(of.format());
    }
    kept.put(&layout);
    save(of, s);
}

/// Changes the layout and keeps it.
pub fn edit<T: Persisted>(of: T, s: &mut State, change: impl FnOnce(&mut Layout)) {
    let kept = of.kept_mut(s);
    let mut layout = kept.layout();
    let before = layout.sort.clone();
    change(&mut layout);
    kept.put(&layout);
    if layout.sort != before {
        of.resorted(s);
    }
    of.edited(s);
    save(of, s);
}

/// A column's starting width: `english`, or what the longest of its possible
/// values needs when another language writes them longer.
pub fn width_for<'a>(english: f32, keys: impl IntoIterator<Item = &'a str>, per_char: f32, pad: f32) -> f32 {
    let longest = keys.into_iter().map(|key| units(&crate::i18n::display(key))).max().unwrap_or(0);
    (longest as f32 * per_char + pad).max(english)
}

/// At least `least`, and what a date with its time takes in the user's language and clock.
#[must_use]
pub fn date_width(least: f32, pad: f32) -> f32 {
    (units(&crate::i18n::moment::sample()) as f32 * 6.0 + pad).max(least)
}

/// Chinese, Japanese and Korean letters are square: twice as wide as the others.
pub fn units(words: &str) -> usize {
    words.chars().map(|letter| if letter >= '\u{2e80}' { 2 } else { 1 }).sum()
}
