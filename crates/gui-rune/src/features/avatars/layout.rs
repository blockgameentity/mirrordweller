//! What the page remembers between runs: grid or table, card size, and the
//! table's columns and sorting. Stored as the web page stored them.

use rune_kit::{SortDir, TableState};
use vrcx_0_contracts::{ConfigWriteEntry, resolve_config_key};

use crate::state::State;
use crate::ui::table_layout::kit::{self, Kept, Persisted};
use crate::ui::table_layout::Format;
#[cfg(test)]
use crate::ui::table_layout::Layout;

const VIEW_KEY: &str = "MyAvatarsViewMode";
const DENSITY_KEY: &str = "VRCX_0_MyAvatarsGridDensity";
const TABLE_KEY: &str = "vrcx-0:table:my-avatars";
/// Older places the card size was kept, newest first.
const LEGACY: [&str; 4] = [
    "VRCX_MyAvatarsGridDensityV2",
    "VRCX_MyAvatarsGridDensity",
    "VRCX_MyAvatarsCardScale",
    "VRCX_MyAvatarsCardSpacing",
];

pub const COLUMNS: [&str; 12] = [
    "name", "customTags", "platforms", "visibility", "timeSpent", "version", "pcPerf",
    "androidPerf", "iosPerf", "updated_at", "created_at", "actions",
];
/// Every column but the name and the menu can be hidden.
pub const HIDEABLE: [&str; 10] = [
    "customTags", "platforms", "visibility", "timeSpent", "version", "pcPerf", "androidPerf",
    "iosPerf", "updated_at", "created_at",
];
pub const SORTABLE: [&str; 10] = [
    "name", "customTags", "visibility", "timeSpent", "version", "pcPerf", "androidPerf",
    "iosPerf", "updated_at", "created_at",
];
const HIDDEN_AT_FIRST: [&str; 6] =
    ["visibility", "version", "pcPerf", "androidPerf", "iosPerf", "created_at"];

const FORMAT: Format = Format {
    columns: &COLUMNS,
    hideable: &HIDEABLE,
    sortable: &SORTABLE,
    first: &["name"],
    last: &["actions"],
    default_sort: Some(("updated_at", true)),
    default_hidden: &HIDDEN_AT_FIRST,
    // The web build once called this column by the field's name.
    aliases: &[("visibility", "releaseStatus")],
    all_visibility: true,
    lockable: false,
    ..Format::DEFAULT
};

/// The table view's columns.
#[derive(Debug, Clone, Copy, Default)]
pub struct Columns;

pub type Table = Kept<Columns>;

impl Persisted for Columns {
    fn name(self) -> &'static str {
        "my-avatars"
    }

    fn storage(self) -> String {
        TABLE_KEY.to_owned()
    }

    fn format(self) -> &'static Format {
        &FORMAT
    }

    fn label(self, id: &str) -> String {
        super::table::label(id)
    }

    fn kept(self, s: &State) -> &Table {
        &s.features.avatars.table
    }

    fn kept_mut(self, s: &mut State) -> &mut Table {
        &mut s.features.avatars.table
    }

    fn resorted(self, s: &mut State) {
        super::refilter(s);
    }

    fn delay_call(self) -> &'static str {
        "my_avatars_table_save_delay"
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Grid,
    Table,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Density {
    #[default]
    Standard,
    Compact,
    Dense,
}

impl Density {
    pub const ALL: [Self; 3] = [Self::Standard, Self::Compact, Self::Dense];

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Compact => "compact",
            Self::Dense => "dense",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|it| it.key() == value.trim())
    }

    /// Narrowest card and the gap between cards.
    #[must_use]
    pub fn card(self) -> (f32, f32) {
        match self {
            Self::Standard => (192.0, 12.0),
            Self::Compact => (156.0, 8.0),
            Self::Dense => (124.0, 6.0),
        }
    }
}

/// The density in the older rows, when the current one was never written.
fn legacy_density(rows: &[String; 4]) -> Option<Density> {
    let [current, alias, scale, _] = rows;
    if rows.iter().all(String::is_empty) {
        return None;
    }
    if let Some(found) = Density::parse(current) {
        return Some(found);
    }
    // The old names were one step larger than the new ones.
    match alias.trim() {
        "compact" => return Some(Density::Standard),
        "dense" => return Some(Density::Compact),
        "micro" => return Some(Density::Dense),
        _ => {}
    }
    Some(match scale.trim().parse::<f64>() {
        Ok(scale) if scale <= 0.45 => Density::Dense,
        Ok(scale) if scale <= 0.55 => Density::Compact,
        _ => Density::Standard,
    })
}

/// The table at its first run: newest change first, rarer columns hidden.
#[must_use]
pub fn fresh() -> Table {
    Table::default()
}

/// The column and whether it runs downwards.
#[must_use]
pub fn sort(table: &TableState) -> (&str, bool) {
    table
        .sort()
        .map_or(("updated_at", true), |(id, dir)| (id, dir == SortDir::Descending))
}

#[cfg(test)]
#[must_use]
pub fn encode(table: &TableState) -> String {
    kit::read(table, &FORMAT).write(&FORMAT, None)
}

#[cfg(test)]
/// Puts a stored layout on `table`; anything unknown in it is ignored.
pub fn apply_table(table: &mut TableState, raw: &str) {
    kit::put(table, &FORMAT, &Layout::parse(&FORMAT, Some(raw)));
}

/// Reads all three, once, the first time the page opens.
pub fn load(s: &mut State) {
    if s.features.avatars.prefs_loaded {
        return;
    }
    s.backend.blocking(
        "app__config_get_values",
        |host| {
            let view = host.config_string(&resolve_config_key(VIEW_KEY), "grid");
            let legacy = LEGACY.map(|key| host.config_string(&resolve_config_key(key), ""));
            let density = host.storage_get(DENSITY_KEY);
            let table = host.storage_get(TABLE_KEY);
            Ok::<_, String>((view, legacy, density, table))
        },
        |s, result, _tx| match result {
            Ok((view, legacy, density, table)) => {
                let slice = &mut s.features.avatars;
                slice.prefs_loaded = true;
                slice.view = if view == "table" { View::Table } else { View::Grid };
                slice.density = density.as_deref().and_then(Density::parse).unwrap_or_default();
                kit::apply(Columns, s, table.as_deref());
                let slice = &mut s.features.avatars;
                if let Some(old) = legacy_density(&legacy) {
                    slice.density = old;
                    migrate(s, old, &legacy);
                }
                super::refilter(s);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Moves an old card size to where it lives now, then drops the old rows.
fn migrate(s: &mut State, density: Density, legacy: &[String; 4]) {
    store(s, DENSITY_KEY, density.key().to_owned());
    let old: Vec<String> = LEGACY
        .iter()
        .zip(legacy)
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, _)| resolve_config_key(key))
        .collect();
    for key in old {
        s.backend.blocking(
            "app__config_remove_value",
            move |host| host.local_data().config_remove_value(key).map_err(|e| e.to_string()),
            |s, result, _tx| {
                if let Err(error) = result {
                    s.ui.toasts.error(error);
                }
            },
        );
    }
}

fn store(s: &State, key: &'static str, value: String) {
    s.backend.blocking(
        "storage_set",
        move |host| {
            host.storage_set(key.to_owned(), value);
            host.storage_flush()
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn set_view(s: &mut State, view: View) {
    s.features.avatars.view = view;
    let value = if view == View::Table { "table" } else { "grid" };
    let key = resolve_config_key(VIEW_KEY);
    s.backend.send("app__config_set_values", move |host| async move {
        host.config_set_values(vec![ConfigWriteEntry { key, value: value.to_owned() }])
    });
}

pub fn set_density(s: &mut State, density: Density) {
    s.features.avatars.density = density;
    store(s, DENSITY_KEY, density.key().to_owned());
}

#[cfg(test)]
pub fn mark_read(s: &mut State, _: String) {
    s.features.avatars.table.mark_read();
}

pub fn save_table(s: &mut State) {
    kit::save(Columns, s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_web_layout_is_read_back_and_written_the_same_way() {
        let mut kept = fresh();
        assert!(kept.table.is_column_hidden("version"));
        apply_table(
            &mut kept.table,
            r#"{"sorting":[{"id":"name","desc":false}],
                "columnVisibility":{"version":true,"releaseStatus":true,"platforms":false},
                "columnOrder":["actions","version","name"]}"#,
        );
        assert_eq!(sort(&kept.table), ("name", false));
        assert!(!kept.table.is_column_hidden("version"));
        assert!(!kept.table.is_column_hidden("visibility"));
        assert!(kept.table.is_column_hidden("platforms"));
        let order = kept.table.column_order();
        assert_eq!((order[0].as_str(), order[1].as_str()), ("name", "version"));
        assert_eq!(order.last().map(String::as_str), Some("actions"));
        let mut again = fresh();
        apply_table(&mut again.table, &encode(&kept.table));
        assert_eq!(encode(&again.table), encode(&kept.table));
    }

    #[test]
    fn old_card_sizes_move_up_a_step() {
        let rows = |a: &str, b: &str, c: &str| [a.into(), b.into(), c.into(), String::new()];
        assert_eq!(legacy_density(&rows("", "", "")), None);
        assert_eq!(legacy_density(&rows("dense", "compact", "")), Some(Density::Dense));
        assert_eq!(legacy_density(&rows("", "dense", "")), Some(Density::Compact));
        assert_eq!(legacy_density(&rows("", "", "0.4")), Some(Density::Dense));
    }
}
