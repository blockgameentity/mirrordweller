//! Blocks, mutes and the other moderations, as VRChat lists them.

mod data;
mod demo;
mod menu;
mod page;
mod phone;

use rune::TextEdit;
pub use demo::demo;
pub use page::{actions, page};

use rune_kit::SortDir;
use crate::ui::table_layout::Format;
use crate::ui::table_layout::kit::{Kept, Persisted};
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
    /// Local days, `YYYY-MM-DD` or empty.
    from: String,
    to: String,
    picker: crate::ui::date_range::Picker,
    request: u64,
    deleting: Option<String>,
    /// The row that was right-clicked, and where.
    menu: Option<(String, rune::PointerPress)>,
    detail: String,
    grid: Kept<Columns>,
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
    let (from, to) = (&moderation.from, &moderation.to);
    moderation.shown = crate::moderation::visible_rows(
        &moderation.rows,
        &moderation.types,
        &moderation.search.text,
        &sorting,
    )
    .into_iter()
    .filter(|row| within(&row.created, from, to))
    .filter_map(|row| index.get(&std::ptr::from_ref(row)).copied())
    .collect();
}

/// Whether `created` falls on a chosen local day; an end left empty is open.
fn within(created: &str, from: &str, to: &str) -> bool {
    if from.is_empty() && to.is_empty() {
        return true;
    }
    let Ok(at) = chrono::DateTime::parse_from_rfc3339(created) else { return false };
    let day = at.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string();
    (from.is_empty() || day.as_str() >= from) && (to.is_empty() || day.as_str() <= to)
}

fn set_range(s: &mut App, from: String, to: String) {
    s.features.people.moderation.from = from;
    s.features.people.moderation.to = to;
    refilter(s);
}

pub fn open(s: &mut App) {
    s.features.people.moderation.detail.clear();
    data::refresh(s);
}

pub fn apply_filters(s: &mut App, raw: Option<&str>) {
    s.features.people.moderation.types = parse_selected_types(raw);
    refilter(s);
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Columns;

const FORMAT: Format = Format {
    columns: &["created", "type", "sourceDisplayName", "targetDisplayName", "action"],
    hideable: &["created", "type", "sourceDisplayName", "action"],
    sortable: &["created", "type"],
    default_sort: Some(("created", true)),
    ..Format::DEFAULT
};

impl Columns {
    pub const STORAGE: &'static str = "vrcx-0:table:moderation";
}

impl Persisted for Columns {
    fn name(self) -> &'static str {
        "moderation"
    }

    fn storage(self) -> String {
        Self::STORAGE.to_owned()
    }

    fn format(self) -> &'static Format {
        &FORMAT
    }

    fn label(self, id: &str) -> String {
        let key = match id {
            "created" => "date",
            "sourceDisplayName" => "source",
            "targetDisplayName" => "target",
            other => other,
        };
        crate::i18n::display(&format!("table.moderation.{key}"))
    }

    fn kept(self, s: &App) -> &Kept<Self> {
        &s.features.people.moderation.grid
    }

    fn kept_mut(self, s: &mut App) -> &mut Kept<Self> {
        &mut s.features.people.moderation.grid
    }

    fn resorted(self, s: &mut App) {
        refilter(s);
    }
}

#[cfg(test)]
mod tests;
