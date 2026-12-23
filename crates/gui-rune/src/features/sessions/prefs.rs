//! The saved settings: the same config rows and storage entry React reads.

use serde_json::Value;
use vrcx_0_contracts::ConfigWriteEntry;

use super::layout::Layout;
use super::model::{KINDS, SESSION_KINDS};
use crate::backend::Host;
use crate::state::State;

const TABLE_KEY: &str = "vrcx-0:table:gameLog";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Sessions,
    Table,
}

/// One view's filters; each view keeps its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub kinds: Vec<&'static str>,
    pub favorites_only: bool,
}

#[derive(Debug, Clone)]
pub struct Prefs {
    pub view: View,
    pub sessions: Filter,
    pub table: Filter,
    /// The visit date range, as ISO instants.
    pub date_from: String,
    pub date_to: String,
    pub layout: Layout,
    pub page_sizes: Vec<usize>,
    pub max_table_size: i64,
    pub search_limit: i64,
    pub hour12: bool,
    pub compact_rows: bool,
    pub show_instance_id: bool,
    /// Age-restricted instances are named.
    pub show_age_gated: bool,
    pub week_starts_on: u32,
    /// Recording is switched off.
    pub disabled: bool,
    pub supported: bool,
    pub available: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            view: View::Sessions,
            sessions: Filter::default(),
            table: Filter::default(),
            date_from: String::new(),
            date_to: String::new(),
            layout: Layout::default(),
            page_sizes: vec![10, 15, 20, 25, 50, 100],
            max_table_size: 0,
            search_limit: 0,
            hour12: false,
            compact_rows: false,
            show_instance_id: false,
            show_age_gated: true,
            week_starts_on: 1,
            disabled: false,
            supported: true,
            available: true,
        }
    }
}

impl Prefs {
    pub fn filter(&self) -> &Filter {
        match self.view {
            View::Sessions => &self.sessions,
            View::Table => &self.table,
        }
    }

    pub fn filter_mut(&mut self) -> &mut Filter {
        match self.view {
            View::Sessions => &mut self.sessions,
            View::Table => &mut self.table,
        }
    }

    /// The kinds this view can be narrowed to.
    pub fn kinds_offered(&self) -> &'static [&'static str] {
        match self.view {
            View::Sessions => &SESSION_KINDS,
            View::Table => &KINDS,
        }
    }
}

/// The stored list, keeping only kinds the view offers.
pub fn parse_kinds(raw: &str, offered: &'static [&'static str]) -> Vec<&'static str> {
    let value: Value = serde_json::from_str(raw).unwrap_or_default();
    let stored: Vec<&str> =
        value.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    offered.iter().copied().filter(|kind| stored.contains(kind)).collect()
}

/// Reads everything from disk. Runs off the UI thread.
pub fn read(host: &Host) -> Prefs {
    let text = |key: &str, fallback: &str| host.config_string(key, fallback);
    let flag = |key: &str| host.config_bool(key, false);
    let number = |key: &str| text(key, "").trim().parse::<i64>().unwrap_or(0).max(0);
    let sizes: Value = serde_json::from_str(&text("tablePageSizes", "[]")).unwrap_or_default();
    let page_sizes: Vec<usize> =
        crate::gamelog::sanitize_page_sizes(&sizes).into_iter().map(|n| n as usize).collect();
    let mut layout = Layout::parse(host.storage_get(TABLE_KEY).as_deref());
    if layout.page_size == 0 {
        layout.page_size = number("tablePageSize").try_into().unwrap_or(0);
    }
    if layout.page_size == 0 {
        layout.page_size = 20;
    }
    layout.page_size = nearest(&page_sizes, layout.page_size);
    let density = text("tableDensity", "");
    let capabilities = vrcx_0_host_desktop::host_capabilities::current_host_capabilities();
    let view = match text("gameLogViewMode", "sessions").as_str() {
        "sessions" => View::Sessions,
        _ => View::Table,
    };
    Prefs {
        view,
        sessions: Filter {
            kinds: parse_kinds(&text("gameLogSessionsFilters", "[]"), &SESSION_KINDS),
            favorites_only: flag("VRCX_gameLogSessionsVIPFilter"),
        },
        table: Filter {
            kinds: parse_kinds(&text("gameLogTableFilters", "[]"), &KINDS),
            favorites_only: flag("VRCX_gameLogTableVIPFilter"),
        },
        date_from: text("gameLogSessionsDateFrom", ""),
        date_to: text("gameLogSessionsDateTo", ""),
        layout,
        page_sizes,
        max_table_size: number("maxTableSize_v2"),
        search_limit: number("searchLimit"),
        hour12: flag("dtHour12"),
        compact_rows: density == "compact" || (density.is_empty() && flag("compactTableMode")),
        show_instance_id: flag("showInstanceIdInLocation"),
        show_age_gated: host.config_bool("VRCX_isAgeGatedInstancesVisible", true),
        week_starts_on: text("weekStartsOn", "1").trim().parse().unwrap_or(1) % 7,
        disabled: flag("gameLogDisabled"),
        supported: capabilities.runtime_game_log_ingest.supported,
        available: capabilities.runtime_game_log_ingest.available,
    }
}

/// The offered page size closest to `wanted`.
pub fn nearest(sizes: &[usize], wanted: usize) -> usize {
    sizes.iter().copied().min_by_key(|size| size.abs_diff(wanted)).unwrap_or(wanted.max(1))
}

fn write(s: &State, key: &'static str, value: String) {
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
    let prefs = &s.features.sessions.prefs;
    let (filters_key, favorites_key, filter) = match prefs.view {
        View::Sessions => {
            ("VRCX_gameLogSessionsFilters", "VRCX_gameLogSessionsVIPFilter", &prefs.sessions)
        }
        View::Table => ("VRCX_gameLogTableFilters", "VRCX_gameLogTableVIPFilter", &prefs.table),
    };
    write(s, filters_key, serde_json::json!(filter.kinds).to_string());
    write(s, favorites_key, filter.favorites_only.to_string());
}

pub fn save_view(s: &State) {
    let view = match s.features.sessions.prefs.view {
        View::Sessions => "sessions",
        View::Table => "table",
    };
    write(s, "gameLogViewMode", view.to_owned());
}

pub fn save_dates(s: &State) {
    let prefs = &s.features.sessions.prefs;
    write(s, "VRCX_gameLogSessionsDateFrom", prefs.date_from.clone());
    write(s, "VRCX_gameLogSessionsDateTo", prefs.date_to.clone());
}

pub fn save_layout(s: &State) {
    let layout = s.features.sessions.prefs.layout.clone();
    s.backend.blocking(
        "storage_set",
        move |host| {
            let value = layout.serialize(host.storage_get(TABLE_KEY).as_deref());
            host.storage_set(TABLE_KEY.to_owned(), value);
            host.storage_flush()
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}
