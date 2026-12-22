//! What the three tables remember: sorting, which columns show, their order and
//! widths. Stored under the same keys and in the same shape as the web tables.

use std::fmt;
use std::marker::PhantomData;

use rune::{El, PointerPress};
use rune_kit::{SortDir, Table, TableState};
use serde_json::{Map, Value, json};

use super::host;
use crate::state::State;

/// One table's columns and where its layout lives.
pub trait Layout: Sized + 'static {
    /// Distinguishes element and menu keys.
    const NAME: &'static str;
    const STORAGE: &'static str;
    const COLUMNS: &'static [&'static str];
    const HIDEABLE: &'static [&'static str];
    const SORTABLE: &'static [&'static str];
    const SORT: (&'static str, SortDir);

    fn label(id: &str) -> String;
    fn keep(s: &State) -> &Keep<Self>;
    fn keep_mut(s: &mut State) -> &mut Keep<Self>;
    /// The sort changed: put the rows in the new order.
    fn resorted(s: &mut State);
}

pub struct Keep<L> {
    pub table: TableState,
    pub locked: bool,
    /// The layout as last read or written; empty until it has been read.
    saved: String,
    pub header_menu: Option<(String, PointerPress)>,
    layout: PhantomData<L>,
}

impl<L: Layout> Default for Keep<L> {
    fn default() -> Self {
        let mut table = TableState::new().key(format!("{}-table", L::NAME));
        table.set_sort(L::SORT.0, L::SORT.1);
        Self { table, locked: false, saved: String::new(), header_menu: None, layout: PhantomData }
    }
}

// `rune-kit`'s table state can be neither cloned nor printed.
impl<L: Layout> Clone for Keep<L> {
    fn clone(&self) -> Self {
        let mut copy = Self::default();
        match self.table.sort() {
            Some((column, dir)) => copy.table.set_sort(column, dir),
            None => copy.table.clear_sort(),
        }
        copy.table.set_column_order(self.table.column_order().to_vec());
        for column in L::COLUMNS {
            copy.table.set_column_hidden(*column, self.table.is_column_hidden(column));
            if let Some(width) = self.table.column_width(column) {
                copy.table.set_column_width(*column, width);
            }
        }
        copy.locked = self.locked;
        copy.saved.clone_from(&self.saved);
        copy
    }
}

impl<L> fmt::Debug for Keep<L> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Keep")
    }
}

/// The stored JSON for what is on screen now.
pub fn encode<L: Layout>(keep: &Keep<L>) -> String {
    let table = &keep.table;
    let sorting: Vec<Value> = table
        .sort()
        .map(|(id, dir)| json!({ "id": id, "desc": dir == SortDir::Descending }))
        .into_iter()
        .collect();
    let visibility: Map<String, Value> = L::HIDEABLE
        .iter()
        .filter(|id| table.is_column_hidden(id))
        .map(|id| ((*id).to_owned(), Value::Bool(false)))
        .collect();
    let sizing: Map<String, Value> = L::COLUMNS
        .iter()
        .filter_map(|id| table.column_width(id).map(|w| ((*id).to_owned(), json!(w.round()))))
        .collect();
    json!({
        "sorting": sorting,
        "columnVisibility": visibility,
        "columnOrder": table.column_order(),
        "columnSizing": sizing,
        "columnOrderLocked": keep.locked,
    })
    .to_string()
}

/// Takes the stored layout the first time it arrives.
pub fn apply<L: Layout>(s: &mut State, raw: Option<&str>) {
    let keep = L::keep_mut(s);
    if !keep.saved.is_empty() {
        return;
    }
    let stored: Value = raw.and_then(|raw| serde_json::from_str(raw).ok()).unwrap_or_default();
    let table = &mut keep.table;
    if let Some(sort) = stored.pointer("/sorting/0") {
        let id = host::text(sort, "id");
        if L::SORTABLE.contains(&id) {
            let desc = sort.get("desc").and_then(Value::as_bool) == Some(true);
            table.set_sort(id, if desc { SortDir::Descending } else { SortDir::Ascending });
        }
    }
    for id in L::HIDEABLE {
        let hidden = stored.pointer(&format!("/columnVisibility/{id}")).and_then(Value::as_bool);
        table.set_column_hidden(*id, hidden == Some(false));
    }
    if let Some(order) = stored.get("columnOrder").and_then(Value::as_array) {
        table.set_column_order(
            order
                .iter()
                .filter_map(Value::as_str)
                .filter(|id| L::COLUMNS.contains(id))
                .map(str::to_owned),
        );
    }
    for id in L::COLUMNS {
        if let Some(width) = stored.pointer(&format!("/columnSizing/{id}")).and_then(Value::as_f64) {
            table.set_column_width(*id, width as f32);
        }
    }
    keep.locked = stored.get("columnOrderLocked").and_then(Value::as_bool) == Some(true);
    keep.saved = encode(keep);
    L::resorted(s);
}

/// Writes the layout if it changed. Nothing is written before it was read.
pub fn save<L: Layout>(s: &mut State) {
    let keep = L::keep_mut(s);
    if keep.saved.is_empty() {
        return;
    }
    let now = encode(keep);
    if now != keep.saved {
        keep.saved.clone_from(&now);
        host::store(s, L::STORAGE, now);
    }
}

pub fn reset<L: Layout>(s: &mut State) {
    let table = &mut L::keep_mut(s).table;
    table.reset_column_order();
    for id in L::COLUMNS {
        table.set_column_hidden(*id, false);
        table.reset_column_width(id);
    }
    save::<L>(s);
}

/// Sorting, column dragging and the header's menu, the same for every table.
pub fn wire<L: Layout>(table: Table<State>, s: &State) -> Table<State> {
    let table = table
        .scroll_wide(true)
        .on_sort(|s: &mut State, _, _, _| {
            L::resorted(s);
            save::<L>(s);
        })
        .on_header_secondary_press(|s: &mut State, id, press, _| {
            L::keep_mut(s).header_menu = Some((id.to_owned(), press));
        });
    if L::keep(s).locked {
        table
    } else {
        table.on_reorder(|s: &mut State, _, _, _| save::<L>(s))
    }
}

/// A right-click menu anchored where it was asked for.
pub fn anchor(key: String) -> El {
    rune::el().key(key)
}
