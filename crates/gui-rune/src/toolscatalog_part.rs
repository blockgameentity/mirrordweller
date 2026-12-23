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
    {
        let (legacy, target) = ("auto-change-status", "presence-room-rules");
        if target == key {
            out.push(format!("tool-{legacy}"));
        }
    }
    out
}

#[cfg(test)]
#[path = "toolscatalog_tests.rs"]
mod tests;
