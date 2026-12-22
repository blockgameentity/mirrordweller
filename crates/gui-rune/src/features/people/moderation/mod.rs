//! Blocks, mutes and the other moderations, as VRChat lists them.

mod data;
mod page;

use rune::TextEdit;
use rune_kit::SortDir;

pub use page::{actions, page};

use crate::features::people::grid::{Keep, Layout};
use crate::moderation::{Row, Sort, parse_selected_types, row_key};
use crate::state::State as App;
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct State {
    pub owner: String,
    rows: Vec<Row>,
    /// Indices into `rows`, filtered and in order.
    shown: Vec<usize>,
    load: Load,
    search: TextEdit,
    types: Vec<String>,
    request: u64,
    deleting: Option<String>,
    detail: String,
    grid: Keep<Columns>,
}

impl State {
    pub fn for_account(owner: String, old: &Self) -> Self {
        Self {
            owner,
            types: old.types.clone(),
            grid: old.grid.clone(),
            request: old.request + 1,
            ..Self::default()
        }
    }

    fn row(&self, at: usize) -> Option<&Row> {
        self.shown.get(at).and_then(|index| self.rows.get(*index))
    }

    fn by_key(&self, key: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row_key(row) == key)
    }
}

fn refilter(s: &mut App) {
    let moderation = &mut s.features.people.moderation;
    let sorting: Vec<Sort> = moderation
        .grid
        .table
        .sort()
        .map(|(id, dir)| Sort { id: id.to_owned(), desc: dir == SortDir::Descending })
        .into_iter()
        .collect();
    let index: std::collections::HashMap<*const Row, usize> =
        moderation.rows.iter().enumerate().map(|(i, row)| (std::ptr::from_ref(row), i)).collect();
    moderation.shown = crate::moderation::visible_rows(
        &moderation.rows,
        &moderation.types,
        &moderation.search.text,
        &sorting,
    )
    .into_iter()
    .filter_map(|row| index.get(&std::ptr::from_ref(row)).copied())
    .collect();
}

pub fn open(s: &mut App) {
    s.features.people.moderation.detail.clear();
    data::refresh(s);
}

pub fn apply_filters(s: &mut App, raw: Option<&str>) {
    s.features.people.moderation.types = parse_selected_types(raw);
    refilter(s);
}

#[derive(Debug)]
pub struct Columns;

impl Layout for Columns {
    const NAME: &'static str = "moderation";
    const STORAGE: &'static str = "vrcx-0:table:moderation";
    const COLUMNS: &'static [&'static str] =
        &["created", "type", "sourceDisplayName", "targetDisplayName", "action"];
    const HIDEABLE: &'static [&'static str] = &["created", "type", "sourceDisplayName", "action"];
    const SORTABLE: &'static [&'static str] = &["created", "type"];
    const SORT: (&'static str, SortDir) = ("created", SortDir::Descending);

    fn label(id: &str) -> String {
        let key = match id {
            "created" => "date",
            "sourceDisplayName" => "source",
            "targetDisplayName" => "target",
            other => other,
        };
        crate::i18n::display(&format!("table.moderation.{key}"))
    }

    fn keep(s: &App) -> &Keep<Self> {
        &s.features.people.moderation.grid
    }

    fn keep_mut(s: &mut App) -> &mut Keep<Self> {
        &mut s.features.people.moderation.grid
    }

    fn resorted(s: &mut App) {
        refilter(s);
    }
}

#[cfg(test)]
mod tests;
