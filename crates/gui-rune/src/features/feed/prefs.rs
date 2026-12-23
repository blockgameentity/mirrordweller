//! The feed's saved settings: the same config rows and storage entries React
//! reads, so nobody loses a layout.

use serde_json::Value;
use vrcx_0_contracts::ConfigWriteEntry;

use super::columns;
use super::kind::{self, Kind};
use super::layout::TableLayout;
use crate::backend::Host;
use crate::feedcolumns::Column;
use crate::state::State;

const DENSITY_KEY: &str = "VRCX_0_FeedColumnsDensity";
const TABLE_KEY: &str = "vrcx-0:table:feed";

/// How the feed is laid out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    Sentences,
    #[default]
    Table,
    Columns,
}

#[derive(Debug, Clone)]
pub struct Prefs {
    pub kinds: Vec<Kind>,
    pub favorites_only: bool,
    pub view: View,
    pub columns: Vec<Column>,
    pub dense: bool,
    pub table: TableLayout,
    pub hidden_users: Vec<String>,
    /// Hidden people lose every entry rather than only their movements.
    pub hide_all: bool,
    pub persistence_disabled: bool,
    pub grouped_groups: Vec<String>,
    pub max_rows: usize,
    pub search_limit: usize,
    pub page_sizes: Vec<usize>,
    pub absolute_time: bool,
    pub hour12: bool,
    pub compact_rows: bool,
    pub week_starts_on: u32,
    pub welcome_seen: bool,
    /// Whether age-gated instances are shown with their details.
    pub show_age_gated: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            kinds: Vec::new(),
            favorites_only: false,
            view: View::Table,
            columns: crate::feedcolumns::default_config(),
            dense: false,
            table: TableLayout::default(),
            hidden_users: Vec::new(),
            hide_all: false,
            persistence_disabled: false,
            grouped_groups: Vec::new(),
            max_rows: 500,
            search_limit: 50_000,
            page_sizes: vec![10, 15, 20, 25, 50, 100],
            absolute_time: false,
            hour12: false,
            compact_rows: false,
            week_starts_on: 1,
            welcome_seen: true,
            show_age_gated: true,
        }
    }
}

fn strings(raw: &str) -> Vec<String> {
    let value: Value = serde_json::from_str(raw).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for entry in value.as_array().into_iter().flatten() {
        let text = entry
            .as_str()
            .or_else(|| entry.get("userId").and_then(Value::as_str))
            .map(str::trim)
            .unwrap_or_default();
        if !text.is_empty() && !out.iter().any(|seen| seen == text) {
            out.push(text.to_owned());
        }
    }
    out
}

fn page_sizes(raw: &str) -> Vec<usize> {
    let value: Value = serde_json::from_str(raw).unwrap_or_default();
    let mut out: Vec<usize> = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            entry.as_u64().or_else(|| entry.as_str().and_then(|text| text.parse().ok()))
        })
        .filter(|size| *size > 0 && *size <= 1000)
        .map(|size| size as usize)
        .collect();
    out.sort_unstable();
    out.dedup();
    if out.is_empty() {
        out = Prefs::default().page_sizes;
    }
    out
}

/// Reads everything from disk. Runs off the UI thread.
pub fn read(host: &Host) -> Prefs {
    let text = |key: &str, fallback: &str| host.config_string(key, fallback);
    let flag = |key: &str, fallback: bool| host.config_bool(key, fallback);
    let number = |key: &str, fallback: usize| {
        text(key, "").trim().parse::<usize>().ok().filter(|n| *n > 0).unwrap_or(fallback)
    };
    let filters = strings(&text("feedTableFilters", "[]"));
    let view = if text("feedViewMode", "table") == "columns" {
        View::Columns
    } else if text("feedListStyle", "table") == "table" {
        View::Table
    } else {
        View::Sentences
    };
    let mut table = TableLayout::parse(host.storage_get(TABLE_KEY).as_deref());
    let sizes = page_sizes(&text("tablePageSizes", "[]"));
    if table.page_size == 0 {
        table.page_size = number("tablePageSize", 20);
    }
    table.page_size = nearest(&sizes, table.page_size);
    let density = text("tableDensity", "");
    Prefs {
        kinds: kind::normalize(filters.iter().filter_map(|name| Kind::parse(name))),
        favorites_only: flag("feedTableVIPFilter", false),
        view,
        columns: columns::parse(&text("feedColumnsConfig", "[]")),
        dense: host.storage_get(DENSITY_KEY).as_deref() == Some("dense"),
        table,
        hidden_users: strings(&text("feedHiddenUsers", "[]")),
        hide_all: flag("feedHiddenUsersHideAll", false),
        persistence_disabled: flag("feedPersistenceDisabled", false),
        grouped_groups: strings(&text("localFavoriteFriendsGroups", "[]")),
        max_rows: number("maxTableSize_v2", 500),
        search_limit: number("searchLimit", 50_000),
        page_sizes: sizes,
        absolute_time: text("feedTimeDisplayMode", "relative") == "absolute",
        hour12: flag("dtHour12", false),
        compact_rows: density == "compact"
            || (density.is_empty() && flag("compactTableMode", false)),
        week_starts_on: text("weekStartsOn", "1").trim().parse().unwrap_or(1) % 7,
        welcome_seen: flag("onboarding_welcome_seen", false),
        show_age_gated: flag("VRCX_isAgeGatedInstancesVisible", true),
    }
}

/// The offered page size closest to `wanted`.
pub fn nearest(sizes: &[usize], wanted: usize) -> usize {
    sizes.iter().copied().min_by_key(|size| size.abs_diff(wanted)).unwrap_or(wanted.max(1))
}

pub fn write(s: &State, key: &'static str, value: String) {
    s.backend.blocking(
        "config_set_values",
        move |host| {
            let key = vrcx_0_contracts::resolve_config_key(key);
            host.config_set_values(vec![ConfigWriteEntry { key, value }])
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn save_filters(s: &State) {
    let prefs = &s.features.feed.prefs;
    let names: Vec<&str> = prefs.kinds.iter().map(|kind| kind.key()).collect();
    write(s, "VRCX_feedTableFilters", serde_json::json!(names).to_string());
    write(s, "VRCX_feedTableVIPFilter", prefs.favorites_only.to_string());
}

pub fn save_view(s: &State) {
    let view = s.features.feed.prefs.view;
    let mode = if view == View::Columns { "columns" } else { "table" };
    write(s, "feedViewMode", mode.to_owned());
    if view != View::Columns {
        let style = if view == View::Table { "table" } else { "sentences" };
        write(s, "feedListStyle", style.to_owned());
    }
}

pub fn save_columns(s: &State) {
    write(s, "feedColumnsConfig", columns::serialize(&s.features.feed.prefs.columns));
}

pub fn save_hidden(s: &State) {
    let list = &s.features.feed.prefs.hidden_users;
    write(s, "feedHiddenUsers", serde_json::json!(list).to_string());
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

pub fn save_density(s: &State) {
    let value = if s.features.feed.prefs.dense { "dense" } else { "compact" };
    store(s, DENSITY_KEY, value.to_owned());
}

pub fn save_table(s: &State) {
    store(s, TABLE_KEY, s.features.feed.prefs.table.serialize());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_people_are_read_from_both_stored_shapes() {
        assert_eq!(strings(r#"["usr_a",{"userId":" usr_b "},"usr_a",""]"#), ["usr_a", "usr_b"]);
        assert!(strings("junk").is_empty());
    }

    #[test]
    fn page_sizes_fall_back_and_the_nearest_is_used() {
        assert_eq!(page_sizes("[50,10,10,0,5000]"), [10, 50]);
        assert_eq!(page_sizes("x"), Prefs::default().page_sizes);
        assert_eq!(nearest(&[10, 50], 40), 50);
    }
}
