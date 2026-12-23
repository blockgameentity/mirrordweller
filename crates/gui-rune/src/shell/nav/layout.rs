//! The stored custom navigation, read and written in the web build's shape.
//!
//! `crate::nav` drops pins it has no page for, dashboards among them, so the
//! shell keeps its own tree.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::nav::{DEFAULT_FOLDER_ICON, DEFINITIONS, definition, is_tool_nav_key};
use crate::toolscatalog::Tool;

pub const DASHBOARD_PREFIX: &str = "dashboard-";
pub const DASHBOARD_KEY: &str = "VRCX_dashboardConfigs";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dashboard {
    pub id: String,
    pub name: String,
    pub icon: String,
}

impl Dashboard {
    #[must_use]
    pub fn key(&self) -> String {
        format!("{DASHBOARD_PREFIX}{}", self.id)
    }
}

/// The dashboards in the stored config row.
#[must_use]
pub fn dashboards(stored: Option<&str>) -> Vec<Dashboard> {
    let parsed: Value = stored.and_then(|raw| serde_json::from_str(raw).ok()).unwrap_or_default();
    let text = |value: &Value, key: &str| {
        value.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_owned()
    };
    parsed["dashboards"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|it| {
            let id = text(it, "id");
            (!id.is_empty()).then(|| Dashboard {
                id,
                name: Some(text(it, "name"))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| crate::i18n::display("dashboard.default_name")),
                icon: Some(text(it, "icon"))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "lucide:LayoutDashboard".to_owned()),
            })
        })
        .collect()
}

/// The tool behind a `tool-…` key that may be pinned.
#[must_use]
pub fn pinned_tool(key: &str) -> Option<&'static Tool> {
    crate::toolscatalog::tool(key.strip_prefix("tool-")?).filter(|tool| tool.nav_eligible)
}

/// A pinned page; an empty `icon` means the page's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaf {
    pub key: String,
    pub icon: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Item(Leaf),
    Folder { id: String, name: String, name_key: String, icon: String, items: Vec<Leaf> },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
    pub nodes: Vec<Node>,
    pub hidden: BTreeSet<String>,
}

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn leaf(value: &Value) -> Option<Leaf> {
    let (key, icon) = match value {
        Value::String(key) => (key.clone(), String::new()),
        other => (text(other, "key"), text(other, "icon")),
    };
    (!key.is_empty()).then_some(Leaf { key, icon })
}

impl Layout {
    /// The stored layout with what is new since it was saved appended. Nothing
    /// stored means nothing is pinned but the dashboards.
    #[must_use]
    pub fn parse(stored: Option<&str>, dashboards: &[Dashboard]) -> Self {
        let parsed: Option<Value> = stored.and_then(|raw| serde_json::from_str(raw).ok());
        let mut layout = Self::default();
        match &parsed {
            Some(value) => {
                let entries = value.get("layout").unwrap_or(value).as_array();
                for entry in entries.into_iter().flatten() {
                    match text(entry, "type").as_str() {
                        "item" => layout.nodes.extend(leaf(entry).map(Node::Item)),
                        "folder" if !text(entry, "id").is_empty() => {
                            layout.nodes.push(Node::Folder {
                                id: text(entry, "id"),
                                name: text(entry, "name"),
                                name_key: text(entry, "nameKey"),
                                icon: text(entry, "icon"),
                                items: entry["items"]
                                    .as_array()
                                    .into_iter()
                                    .flatten()
                                    .filter_map(leaf)
                                    .collect(),
                            });
                        }
                        _ => {}
                    }
                }
                layout.hidden = value["hiddenKeys"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|key| key.as_str().map(str::to_owned))
                    .filter(|key| !is_tool_nav_key(key))
                    .collect();
                let placed = layout.keys();
                let new: Vec<Leaf> = DEFINITIONS
                    .iter()
                    .filter(|d| !is_tool_nav_key(d.key))
                    .map(|d| d.key.to_owned())
                    .filter(|key| !placed.contains(key) && !layout.hidden.contains(key))
                    .map(|key| Leaf { key, icon: String::new() })
                    .collect();
                layout.nodes.extend(new.into_iter().map(Node::Item));
            }
            None => {
                layout.hidden = DEFINITIONS
                    .iter()
                    .filter(|d| !is_tool_nav_key(d.key))
                    .map(|d| d.key.to_owned())
                    .collect();
            }
        }
        // A key must name a page or a dashboard that still exists, once.
        let known: BTreeSet<String> = dashboards.iter().map(Dashboard::key).collect();
        let mut seen = BTreeSet::new();
        let mut keep = |leaf: &Leaf| {
            (definition(&leaf.key).is_some() || pinned_tool(&leaf.key).is_some() || known.contains(&leaf.key))
                && seen.insert(leaf.key.clone())
        };
        layout.nodes.retain_mut(|node| match node {
            Node::Item(leaf) => keep(leaf),
            Node::Folder { items, .. } => {
                items.retain(&mut keep);
                true
            }
        });
        let placed = layout.keys();
        for key in known {
            if !placed.contains(&key) && !layout.hidden.contains(&key) {
                layout.nodes.push(Node::Item(Leaf { key, icon: String::new() }));
            }
        }
        layout
    }

    #[must_use]
    pub fn keys(&self) -> BTreeSet<String> {
        self.nodes
            .iter()
            .flat_map(|node| match node {
                Node::Item(leaf) => std::slice::from_ref(leaf),
                Node::Folder { items, .. } => items.as_slice(),
            })
            .map(|leaf| leaf.key.clone())
            .collect()
    }

    /// The pins in the order shown, folders flattened.
    #[must_use]
    pub fn leaves(&self) -> Vec<&Leaf> {
        self.nodes
            .iter()
            .flat_map(|node| match node {
                Node::Item(leaf) => std::slice::from_ref(leaf),
                Node::Folder { items, .. } => items.as_slice(),
            })
            .collect()
    }

    /// The JSON the web build stores; empty folders are dropped.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let item = |leaf: &Leaf| {
            if leaf.icon.is_empty() {
                json!({ "type": "item", "key": leaf.key })
            } else {
                json!({ "type": "item", "key": leaf.key, "icon": leaf.icon })
            }
        };
        let nodes: Vec<Value> = self
            .nodes
            .iter()
            .filter_map(|node| match node {
                Node::Item(leaf) => Some(item(leaf)),
                Node::Folder { items, .. } if items.is_empty() => None,
                Node::Folder { id, name, name_key, icon, items } => Some(json!({
                    "type": "folder",
                    "id": id,
                    "name": name,
                    "nameKey": (!name_key.is_empty()).then_some(name_key),
                    "icon": if icon.is_empty() { DEFAULT_FOLDER_ICON } else { icon },
                    "items": items.iter().map(|leaf| if leaf.icon.is_empty() {
                        Value::String(leaf.key.clone())
                    } else {
                        json!({ "key": leaf.key, "icon": leaf.icon })
                    }).collect::<Vec<_>>(),
                })),
            })
            .collect();
        json!({ "layout": nodes, "hiddenKeys": self.hidden })
    }

    /// Takes `key` out of wherever it is.
    pub fn take(&mut self, key: &str) -> Option<Leaf> {
        for at in 0..self.nodes.len() {
            match &mut self.nodes[at] {
                Node::Item(leaf) if leaf.key == key => {
                    let Node::Item(leaf) = self.nodes.remove(at) else { return None };
                    return Some(leaf);
                }
                Node::Folder { items, .. } => {
                    if let Some(i) = items.iter().position(|leaf| leaf.key == key) {
                        return Some(items.remove(i));
                    }
                }
                Node::Item(_) => {}
            }
        }
        None
    }

    pub fn hide(&mut self, key: &str) {
        if self.take(key).is_some() && !is_tool_nav_key(key) {
            self.hidden.insert(key.to_owned());
        }
    }

    pub fn show(&mut self, key: &str) {
        self.hidden.remove(key);
        if !self.keys().contains(key) {
            self.nodes.push(Node::Item(Leaf { key: key.to_owned(), icon: String::new() }));
        }
    }

    /// Puts `key` before the Tools entry, or at the end, as pinning a tool does.
    pub fn pin_before_tools(&mut self, key: &str) {
        self.hidden.remove(key);
        if self.keys().contains(key) {
            return;
        }
        let at = self
            .nodes
            .iter()
            .position(|node| {
                matches!(node, Node::Item(leaf) if leaf.key == "tools" || leaf.key == "direct-access")
            })
            .unwrap_or(self.nodes.len());
        self.nodes.insert(at, Node::Item(Leaf { key: key.to_owned(), icon: String::new() }));
    }

    pub fn move_into(&mut self, key: &str, folder: &str) {
        let exists = self
            .nodes
            .iter()
            .any(|node| matches!(node, Node::Folder { id, .. } if id == folder));
        if !exists {
            return;
        }
        let Some(leaf) = self.take(key) else { return };
        for node in &mut self.nodes {
            if let Node::Folder { id, items, .. } = node {
                if id == folder {
                    items.push(leaf);
                    return;
                }
            }
        }
    }

    /// Replaces a folder by its items.
    pub fn ungroup(&mut self, folder: &str) {
        let found = self
            .nodes
            .iter()
            .position(|node| matches!(node, Node::Folder { id, .. } if id == folder));
        let Some(at) = found else { return };
        if let Node::Folder { items, .. } = self.nodes.remove(at) {
            self.nodes.splice(at..at, items.into_iter().map(Node::Item));
        }
    }

    /// Moves a pin or folder one place among its neighbours.
    pub fn shift(&mut self, id: &str, up: bool) {
        fn swap<T>(list: &mut [T], at: usize, up: bool) {
            let to = if up { at.checked_sub(1) } else { Some(at + 1) };
            if let Some(to) = to.filter(|to| *to < list.len()) {
                list.swap(at, to);
            }
        }
        let top = self.nodes.iter().position(|node| match node {
            Node::Item(leaf) => leaf.key == id,
            Node::Folder { id: folder, .. } => folder == id,
        });
        if let Some(at) = top {
            swap(&mut self.nodes, at, up);
            return;
        }
        for node in &mut self.nodes {
            if let Node::Folder { items, .. } = node {
                if let Some(at) = items.iter().position(|leaf| leaf.key == id) {
                    swap(items, at, up);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boards() -> Vec<Dashboard> {
        dashboards(Some(r#"{"dashboards":[{"id":"a","name":"Mine"}]}"#))
    }

    #[test]
    fn a_pinned_tool_is_kept_with_nothing_else_added() {
        let mut layout = Layout::parse(None, &[]);
        layout.pin_before_tools("tool-registry-backup");
        layout.pin_before_tools("tool-registry-backup");
        let again = Layout::parse(Some(&layout.to_json().to_string()), &[]);
        assert_eq!(again.keys().into_iter().collect::<Vec<_>>(), ["tool-registry-backup"]);
    }

    #[test]
    fn nothing_stored_pins_only_the_dashboards() {
        let layout = Layout::parse(None, &boards());
        assert_eq!(layout.keys().into_iter().collect::<Vec<_>>(), ["dashboard-a"]);
    }

    #[test]
    fn a_saved_layout_round_trips_with_folders_and_dashboards() {
        let mut layout = Layout::parse(None, &boards());
        layout.show("feed");
        layout.nodes.push(Node::Folder {
            id: "f".to_owned(),
            name: "Mine".to_owned(),
            name_key: String::new(),
            icon: String::new(),
            items: Vec::new(),
        });
        layout.move_into("dashboard-a", "f");
        let again = Layout::parse(Some(&layout.to_json().to_string()), &boards());
        assert_eq!(again.leaves().iter().map(|l| l.key.as_str()).collect::<Vec<_>>(), [
            "feed",
            "dashboard-a"
        ]);
        layout.ungroup("f");
        assert_eq!(layout.nodes.len(), 2);
    }
}
