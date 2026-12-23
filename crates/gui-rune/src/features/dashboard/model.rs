//! The stored dashboards, in React's format (`VRCX_dashboardConfigs`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use crate::dashboard::{DEFAULT_ICON, row_key};

/// One row: one or two panels, side by side or stacked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub id: Option<String>,
    /// `Null`, a page key, or `{key, config}`.
    pub panels: Vec<Value>,
    pub vertical: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Board {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub rows: Vec<Row>,
}

/// How big the user dragged things, in percent. Kept apart from the boards, as
/// the web kept it in its own storage.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sizes {
    pub rows: Vec<f32>,
    /// The first panel's share, by row key.
    pub split: BTreeMap<String, f32>,
}

pub const MIN_ROW: f32 = 10.0;
pub const MIN_PANEL: f32 = 20.0;

fn panel(value: &Value) -> Value {
    match value {
        Value::String(key) if !key.is_empty() => value.clone(),
        Value::Object(map) => match map.get("key").and_then(Value::as_str) {
            Some(key) if !key.is_empty() => {
                let config = map.get("config").filter(|c| c.is_object()).cloned();
                json!({ "key": key, "config": config.unwrap_or_else(|| json!({})) })
            }
            _ => Value::Null,
        },
        _ => Value::Null,
    }
}

fn row(value: &Value) -> Option<Row> {
    let panels: Vec<Value> =
        value.get("panels")?.as_array()?.iter().take(2).map(panel).collect();
    (!panels.is_empty()).then(|| Row {
        id: value
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned),
        panels,
        vertical: value.get("direction").and_then(Value::as_str) == Some("vertical"),
    })
}

/// Reads the stored row, dropping what React would drop.
#[must_use]
pub fn parse(raw: &str) -> Vec<Board> {
    let value: Value = serde_json::from_str(raw).unwrap_or_default();
    let list = value.get("dashboards").and_then(Value::as_array);
    list.into_iter()
        .flatten()
        .filter_map(|board| {
            let text = |key: &str| {
                board.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_owned()
            };
            let id = text("id");
            let name = Some(text("name")).filter(|n| !n.is_empty());
            let icon = Some(text("icon")).filter(|i| !i.is_empty());
            (!id.is_empty()).then(|| Board {
                id,
                name: name.unwrap_or_else(|| crate::i18n::display("dashboard.default_name")),
                icon: icon.unwrap_or_else(|| DEFAULT_ICON.to_owned()),
                rows: board
                    .get("rows")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(row)
                    .collect(),
            })
        })
        .collect()
}

#[must_use]
pub fn to_json(boards: &[Board]) -> String {
    let dashboards: Vec<Value> = boards
        .iter()
        .map(|board| {
            let rows: Vec<Value> = board.rows.iter().map(Row::to_json).collect();
            json!({ "id": board.id, "name": board.name, "icon": board.icon, "rows": rows })
        })
        .collect();
    json!({ "dashboards": dashboards }).to_string()
}

/// A random-looking id in the shape of a UUID.
#[must_use]
pub fn new_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let salt = COUNTER.fetch_add(1, Ordering::Relaxed);
    let a = nanos ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let b = a.wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ (a >> 29);
    format!(
        "{:08x}-{:04x}-4{:03x}-a{:03x}-{:012x}",
        (a >> 32) as u32,
        (a >> 16) & 0xffff,
        a & 0xfff,
        (b >> 48) & 0xfff,
        b & 0xffff_ffff_ffff
    )
}

/// The name a new dashboard gets: `base`, then `base 1`, `base 2`, …
#[must_use]
pub fn next_name(boards: &[Board], base: &str) -> String {
    let taken = |name: &str| boards.iter().any(|b| b.name == name);
    if !taken(base) {
        return base.to_owned();
    }
    (1..).map(|n| format!("{base} {n}")).find(|name| !taken(name)).unwrap_or_default()
}

impl Row {
    #[must_use]
    pub fn new(panels: usize, vertical: bool) -> Self {
        Self { id: Some(new_id()), panels: vec![Value::Null; panels.clamp(1, 2)], vertical }
    }

    #[must_use]
    pub fn to_json(&self) -> Value {
        let direction = if self.vertical { "vertical" } else { "horizontal" };
        match &self.id {
            Some(id) => json!({ "id": id, "panels": self.panels, "direction": direction }),
            None => json!({ "panels": self.panels, "direction": direction }),
        }
    }

    #[must_use]
    pub fn key(&self) -> String {
        row_key(Some(&self.to_json()))
    }
}

impl Board {
    pub fn add_row(&mut self, at: usize, panels: usize, vertical: bool) {
        self.rows.insert(at.min(self.rows.len()), Row::new(panels, vertical));
    }

    pub fn remove_row(&mut self, at: usize) {
        if at < self.rows.len() {
            self.rows.remove(at);
        }
    }

    /// Removes a panel, and its row with the last one.
    pub fn remove_panel(&mut self, row: usize, panel: usize) {
        let Some(entry) = self.rows.get_mut(row) else { return };
        if panel < entry.panels.len() {
            entry.panels.remove(panel);
        }
        if entry.panels.is_empty() {
            self.rows.remove(row);
        }
    }

    /// Sets a panel; index 1 of a one-panel row adds the second.
    pub fn set_panel(&mut self, row: usize, panel: usize, value: Value) {
        let Some(entry) = self.rows.get_mut(row) else { return };
        if panel < entry.panels.len() {
            entry.panels[panel] = value;
        } else if panel == entry.panels.len() && panel < 2 {
            entry.panels.push(value);
        }
    }

    #[must_use]
    pub fn panel(&self, row: usize, panel: usize) -> Option<&Value> {
        self.rows.get(row)?.panels.get(panel)
    }

    /// Gives every row an id, as React did on save.
    pub fn fill_ids(&mut self) {
        for row in &mut self.rows {
            if row.id.is_none() {
                row.id = Some(new_id());
            }
        }
    }
}

impl Sizes {
    /// The share of each of `count` rows, summing to 100.
    #[must_use]
    pub fn row_shares(&self, count: usize) -> Vec<f32> {
        if count == 0 {
            return Vec::new();
        }
        if self.rows.len() == count && self.rows.iter().all(|s| *s >= MIN_ROW - 0.01) {
            return self.rows.clone();
        }
        vec![100.0 / count as f32; count]
    }

    #[must_use]
    pub fn first_share(&self, key: &str) -> f32 {
        self.split.get(key).copied().unwrap_or(50.0).clamp(MIN_PANEL, 100.0 - MIN_PANEL)
    }

    /// Moves the line under row `at` so that row is `share` percent.
    pub fn drag_row(&mut self, count: usize, at: usize, share: f32) {
        let mut shares = self.row_shares(count);
        if at + 1 >= shares.len() {
            return;
        }
        let pair = shares[at] + shares[at + 1];
        shares[at] = share.clamp(MIN_ROW, (pair - MIN_ROW).max(MIN_ROW));
        shares[at + 1] = pair - shares[at];
        self.rows = shares;
    }
}

/// Reads every board's sizes.
#[must_use]
pub fn parse_sizes(raw: &str) -> BTreeMap<String, Sizes> {
    let value: Value = serde_json::from_str(raw).unwrap_or_default();
    value
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, entry)| {
            let number = |v: &Value| v.as_f64().map(|n| n as f32);
            let rows = entry
                .get("rows")
                .and_then(Value::as_array)
                .map(|list| list.iter().filter_map(number).collect())
                .unwrap_or_default();
            let split = entry
                .get("split")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .filter_map(|(key, v)| Some((key.clone(), number(v)?)))
                .collect();
            (id.clone(), Sizes { rows, split })
        })
        .collect()
}

#[must_use]
pub fn sizes_json(sizes: &BTreeMap<String, Sizes>) -> String {
    let map: serde_json::Map<String, Value> = sizes
        .iter()
        .map(|(id, s)| (id.clone(), json!({ "rows": s.rows, "split": s.split })))
        .collect();
    Value::Object(map).to_string()
}
