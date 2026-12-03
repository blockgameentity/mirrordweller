use super::*;

/// `legacyToolKeyAliases`: the one key the catalog renamed.
#[must_use]
pub fn normalize_pinned_tool_key(key: &str) -> &str {
    match key {
        "auto-change-status" => "presence-room-rules",
        other => other,
    }
}

/// The tool with `key`, after the legacy alias is applied.
#[must_use]
pub fn tool(key: &str) -> Option<&'static Tool> {
    let key = normalize_pinned_tool_key(key);
    TOOLS.iter().find(|tool| tool.key == key)
}

/// Whether `key` names a tool the catalog knows.
#[must_use]
pub fn is_known(key: &str) -> bool {
    tool(key).is_some()
}

/// `normalizeQuickAccessToolKeys`: known, de-aliased keys, one each.
#[must_use]
pub fn normalize_quick_access(keys: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in keys {
        let key = normalize_pinned_tool_key(key);
        if !is_known(key) || out.iter().any(|existing| existing == key) {
            continue;
        }
        out.push(key.to_owned());
    }
    out
}

/// `parseQuickAccessToolKeys`: the stored JSON array, normalised.
#[must_use]
pub fn parse_quick_access(value: &str) -> Vec<String> {
    match serde_json::from_str::<serde_json::Value>(value) {
        Ok(serde_json::Value::Array(items)) => {
            let keys: Vec<&str> = items.iter().filter_map(|item| item.as_str()).collect();
            normalize_quick_access(&keys)
        }
        _ => Vec::new(),
    }
}

/// `normalizeRecentToolKeys`: the same, capped at [`RECENT_TOOLS_LIMIT`].
#[must_use]
pub fn normalize_recent(keys: &[&str]) -> Vec<String> {
    let mut out = normalize_quick_access(keys);
    out.truncate(RECENT_TOOLS_LIMIT);
    out
}

/// `getEquivalentToolNavKeys`: the nav keys a tool answers to, as `tool-…`.
#[must_use]
pub fn equivalent_nav_keys(key: &str) -> Vec<String> {
    let key = normalize_pinned_tool_key(key);
    let mut out = vec![format!("tool-{key}")];
    for (legacy, target) in [("auto-change-status", "presence-room-rules")] {
        if target == key {
            out.push(format!("tool-{legacy}"));
        }
    }
    out
}

/// `isToolNavKey`.
#[must_use]
pub fn is_tool_nav_key(key: &str) -> bool {
    key.starts_with("tool-")
}

/// `getToolsByCategory`.
#[must_use]
pub fn tools_in(category: &str) -> Vec<&'static Tool> {
    TOOLS.iter().filter(|tool| tool.category == category).collect()
}

/// The catalog grouped into the page's eight sections.
#[must_use]
pub fn sections() -> Vec<(&'static Category, Vec<&'static Tool>)> {
    CATEGORIES
        .iter()
        .map(|category| (category, tools_in(category.key)))
        .collect()
}

/// `collectLayoutKeys`: the nav keys a stored sidebar layout already holds.
#[must_use]
pub fn collect_layout_keys(layout: &serde_json::Value) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let Some(items) = layout.as_array() else {
        return keys;
    };
    for entry in items {
        match entry.get("type").and_then(serde_json::Value::as_str) {
            Some("item") => {
                if let Some(key) = entry.get("key").and_then(serde_json::Value::as_str) {
                    keys.push(key.to_owned());
                }
            }
            Some("folder") => {
                if let Some(children) = entry.get("items").and_then(serde_json::Value::as_array) {
                    for child in children {
                        let key = match child {
                            serde_json::Value::String(text) => text.as_str(),
                            other => other.get("key").and_then(serde_json::Value::as_str).unwrap_or(""),
                        };
                        if !key.is_empty() {
                            keys.push(key.to_owned());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    keys
}

/// `insertToolNavItem`: adds `nav_key` before the tools entry, or at the end.
#[must_use]
pub fn insert_tool_nav_item(layout: &serde_json::Value, nav_key: &str) -> serde_json::Value {
    let mut items = layout.as_array().cloned().unwrap_or_default();
    if collect_layout_keys(layout).iter().any(|key| key == nav_key) {
        return serde_json::Value::Array(items);
    }
    let entry = serde_json::json!({ "type": "item", "key": nav_key });
    let position = items.iter().position(|item| {
        item.get("type").and_then(serde_json::Value::as_str) == Some("item")
            && matches!(
                item.get("key").and_then(serde_json::Value::as_str),
                Some("tools") | Some("direct-access")
            )
    });
    match position {
        Some(index) => items.insert(index, entry),
        None => items.push(entry),
    }
    serde_json::Value::Array(items)
}

/// `removeToolNavItem`: drops the entries for `nav_keys` from the layout.
#[must_use]
pub fn remove_tool_nav_item(layout: &serde_json::Value, nav_keys: &[&str]) -> serde_json::Value {
    let mut out: Vec<serde_json::Value> = Vec::new();
    let Some(items) = layout.as_array() else {
        return serde_json::Value::Array(out);
    };
    for entry in items {
        match entry.get("type").and_then(serde_json::Value::as_str) {
            Some("item") => {
                let key = entry.get("key").and_then(serde_json::Value::as_str).unwrap_or("");
                if !nav_keys.contains(&key) {
                    out.push(entry.clone());
                }
            }
            Some("folder") => {
                let mut children: Vec<serde_json::Value> = Vec::new();
                if let Some(list) = entry.get("items").and_then(serde_json::Value::as_array) {
                    for child in list {
                        let key = match child {
                            serde_json::Value::String(text) => text.as_str(),
                            other => other.get("key").and_then(serde_json::Value::as_str).unwrap_or(""),
                        };
                        if !nav_keys.contains(&key) {
                            children.push(child.clone());
                        }
                    }
                }
                if !children.is_empty() {
                    let mut next = entry.clone();
                    next["items"] = serde_json::Value::Array(children);
                    out.push(next);
                }
            }
            _ => out.push(entry.clone()),
        }
    }
    serde_json::Value::Array(out)
}

#[cfg(test)]
#[path = "toolscatalog_tests.rs"]
mod tests;
