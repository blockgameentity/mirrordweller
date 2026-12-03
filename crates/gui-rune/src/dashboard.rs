//! Dashboard panel config, ported 1:1 from
//! `src/features/dashboard/dashboardConfig.ts`.

use serde_json::{Map, Value, json};

/// `DASHBOARD_INSTANCE_WIDGET_DEFAULT_COLUMNS`.
pub static INSTANCE_DEFAULT_COLUMNS: &[&str] = &["icon", "displayName", "timer"];

/// `DASHBOARD_INSTANCE_WIDGET_COLUMN_DEFINITIONS` keys.
pub static INSTANCE_COLUMN_KEYS: &[&str] =
    &["icon", "displayName", "rank", "timer", "platform", "language", "status"];

/// The filter types the feed and game-log widgets offer.
pub static FILTER_TYPES: &[&str] = &["gps", "online", "offline", "friend", "avatar", "location"];

/// `isDashboardConfig`: a plain object, not an array.
fn is_config(value: &Value) -> bool {
    value.is_object()
}

/// `getDashboardPanelConfig`: the panel's `config` when it is an object.
#[must_use]
pub fn panel_config(panel: Option<&Value>) -> Map<String, Value> {
    let Some(panel) = panel.filter(|p| is_config(p)) else {
        return Map::new();
    };
    panel
        .get("config")
        .filter(|config| is_config(config))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// `cloneDashboardConfig`: a deep copy via JSON, so callers never alias.
#[must_use]
pub fn clone_config(value: &Value) -> Map<String, Value> {
    if !is_config(value) {
        return Map::new();
    }
    let cloned: Value = serde_json::from_str(&value.to_string()).unwrap_or(Value::Null);
    cloned
        .as_object()
        .cloned()
        .unwrap_or_default()
}

/// `createDashboardWidgetPanelValue`.
#[must_use]
pub fn widget_panel_value(panel_key: &str, config: &Value) -> Value {
    json!({ "key": panel_key, "config": Value::Object(clone_config(config)) })
}

/// `getDashboardFilterList`: the `filters` array, or empty.
#[must_use]
pub fn filter_list(config: Option<&Value>) -> Vec<Value> {
    config
        .and_then(|config| config.get("filters"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// `isDashboardFilterActive`: an empty list means every filter shows.
#[must_use]
pub fn filter_active(config: Option<&Value>, filter_type: &str) -> bool {
    let filters = filter_list(config);
    filters.is_empty() || filters.iter().any(|entry| entry.as_str() == Some(filter_type))
}

/// `getNextDashboardFilterConfig`: toggling the last active filter clears the
/// list back to "show everything", and selecting all of them does the same.
#[must_use]
pub fn next_filter_config(
    config: &Value,
    filter_type: &str,
    filter_types: &[&str],
) -> Map<String, Value> {
    let mut next = config.as_object().cloned().unwrap_or_default();
    let current = filter_list(Some(config));
    let filters: Vec<Value> = if current.is_empty() {
        filter_types
            .iter()
            .filter(|entry| **entry != filter_type)
            .map(|entry| json!(entry))
            .collect()
    } else if current.iter().any(|entry| entry.as_str() == Some(filter_type)) {
        // Removing the last remaining filter empties the list, which reads back
        // as "everything on" — the same shortcut the web build takes.
        current
            .iter()
            .filter(|entry| entry.as_str() != Some(filter_type))
            .cloned()
            .collect()
    } else {
        let mut filters: Vec<Value> = current
            .iter()
            .filter(|entry| entry.is_string())
            .cloned()
            .collect();
        filters.push(json!(filter_type));
        if filters.len() == filter_types.len() {
            filters.clear();
        }
        filters
    };
    next.insert("filters".into(), Value::Array(filters));
    next
}

/// `getDashboardInstanceWidgetColumns`: strings only, deduplicated, with
/// `displayName` forced to the front; an empty result is the defaults.
#[must_use]
pub fn instance_columns(config: Option<&Value>) -> Vec<String> {
    let source: Vec<Value> = config
        .and_then(|config| config.get("columns"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_else(|| INSTANCE_DEFAULT_COLUMNS.iter().map(|c| json!(c)).collect());

    let mut columns: Vec<String> = Vec::new();
    for entry in source {
        let Some(column) = entry.as_str().filter(|column| !column.is_empty()) else {
            continue;
        };
        if !columns.iter().any(|existing| existing == column) {
            columns.push(column.to_owned());
        }
    }
    if !columns.iter().any(|column| column == "displayName") {
        columns.insert(0, "displayName".to_owned());
    }
    if columns.is_empty() {
        return INSTANCE_DEFAULT_COLUMNS.iter().map(|c| (*c).to_owned()).collect();
    }
    columns
}

/// `getKnownDashboardInstanceWidgetColumns`: only defined columns survive.
#[must_use]
pub fn known_instance_columns(config: Option<&Value>) -> Vec<String> {
    let mut columns: Vec<String> = instance_columns(config)
        .into_iter()
        .filter(|column| INSTANCE_COLUMN_KEYS.contains(&column.as_str()))
        .collect();
    if !columns.iter().any(|column| column == "displayName") {
        columns.insert(0, "displayName".to_owned());
    }
    if columns.is_empty() {
        return INSTANCE_DEFAULT_COLUMNS.iter().map(|c| (*c).to_owned()).collect();
    }
    columns
}

/// `getNextDashboardInstanceColumnConfig`: toggles a known column, keeping any
/// unknown ones the user already has at the end.
#[must_use]
pub fn next_instance_column_config(config: &Value, column_key: &str) -> Map<String, Value> {
    let mut next = config.as_object().cloned().unwrap_or_default();
    if column_key == "displayName" {
        return next;
    }
    let source = instance_columns(Some(config));
    let unknown: Vec<String> = source
        .iter()
        .filter(|column| !INSTANCE_COLUMN_KEYS.contains(&column.as_str()))
        .cloned()
        .collect();
    let known = known_instance_columns(Some(config));
    let mut next_known: Vec<String> = if known.iter().any(|column| column == column_key) {
        known
            .into_iter()
            .filter(|column| column != column_key)
            .collect()
    } else {
        let mut extended = known;
        extended.push(column_key.to_owned());
        extended
    };
    if !next_known.iter().any(|column| column == "displayName") {
        next_known.insert(0, "displayName".to_owned());
    }
    next_known.extend(unknown);
    next.insert(
        "columns".into(),
        Value::Array(next_known.into_iter().map(Value::String).collect()),
    );
    next
}

/// `resolveDashboardPanelKey`: a string panel is its own key.
#[must_use]
pub fn resolve_panel_key(panel: Option<&Value>) -> Option<String> {
    let panel = panel?;
    if let Some(key) = panel.as_str() {
        return Some(key.to_owned());
    }
    panel.get("key").and_then(Value::as_str).map(str::to_owned)
}

/// `DASHBOARD_PANEL_KEY_ALIASES`.
pub static PANEL_KEY_ALIASES: &[(&str, &str)] = &[
    ("social/friend-log", "friend-log"),
    ("social/friend-list", "friend-list"),
    ("social/moderation", "moderation"),
];

/// `normalizeDashboardPanelKey`: trims and resolves the legacy aliases.
#[must_use]
pub fn normalize_panel_key(key: Option<&str>) -> String {
    let normalized = key.unwrap_or("").trim();
    PANEL_KEY_ALIASES
        .iter()
        .find(|(alias, _)| *alias == normalized)
        .map_or_else(|| normalized.to_owned(), |(_, target)| (*target).to_owned())
}

/// `getDashboardRowKey`: the trimmed id, or a `legacy-<base36>` hash of the
/// row's direction and panel keys.
#[must_use]
pub fn row_key(row: Option<&Value>) -> String {
    let Some(row) = row.filter(|r| is_config(r)) else {
        return hash_row_key("horizontal", &[]);
    };
    if let Some(id) = row.get("id").and_then(Value::as_str) {
        let trimmed = id.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    let direction = if row.get("direction").and_then(Value::as_str) == Some("vertical") {
        "vertical"
    } else {
        "horizontal"
    };
    let panels: Vec<String> = row
        .get("panels")
        .and_then(Value::as_array)
        .map(|panels| {
            panels
                .iter()
                .map(|panel| {
                    panel
                        .as_str()
                        .map(str::to_owned)
                        .or_else(|| panel.get("key").and_then(Value::as_str).map(str::to_owned))
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default();
    hash_row_key(direction, &panels)
}

fn hash_row_key(direction: &str, panels: &[String]) -> String {
    // The web build hashes `JSON.stringify({direction, panels})`, so the text
    // has to match byte for byte.
    let source = json!({ "direction": direction, "panels": panels }).to_string();
    // u32 arithmetic already wraps at 32 bits, which is what `>>> 0` does in JS.
    let mut hash: u32 = 0;
    for unit in source.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    format!("legacy-{}", to_base36(hash))
}

fn to_base36(mut value: u32) -> String {
    if value == 0 {
        return "0".to_owned();
    }
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    while value > 0 {
        out.push(DIGITS[(value % 36) as usize]);
        value /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// `createDashboardPanelSelectOptions` labels, for the three definition groups.
pub static SELECT_OPTION_LABEL_KEYS: [&str; 3] = [
    "view.dashboard.dynamic.widget_value",
    "view.dashboard.dynamic.page_value",
    "view.dashboard.dynamic.existing_value",
];

/// `dashboardPagePanelComponentMap`: which route a dashboard panel embeds.
///
/// The `social/` prefixed and short aliases resolve to the same page as their
/// canonical key, exactly as the web registry does.
pub static PAGE_PANELS: [(&str, crate::Route); 18] = [
    ("feed", crate::Route::Feed),
    ("friends-locations", crate::Route::FriendLocations),
    ("game-log", crate::Route::GameLog),
    ("player-list", crate::Route::PlayerList),
    ("search", crate::Route::Search),
    ("favorite-friends", crate::Route::FavoriteFriends),
    ("favorite-worlds", crate::Route::FavoriteWorlds),
    ("favorite-avatars", crate::Route::FavoriteAvatars),
    ("social/friend-log", crate::Route::FriendLog),
    ("social/friend-list", crate::Route::FriendList),
    ("social/moderation", crate::Route::Moderation),
    ("notification", crate::Route::Notification),
    ("my-avatars", crate::Route::MyAvatars),
    ("friend-log", crate::Route::FriendLog),
    ("friend-list", crate::Route::FriendList),
    ("moderation", crate::Route::Moderation),
    ("vrchat-log", crate::Route::VrchatLog),
    ("tools", crate::Route::Tools),
];

/// `getDashboardPagePanelComponent`: the route a key embeds, trimmed, or `None`.
pub fn page_panel(key: Option<&str>) -> Option<crate::Route> {
    let key = key?.trim();
    if key.is_empty() {
        return None;
    }
    PAGE_PANELS
        .iter()
        .find(|(value, _)| *value == key)
        .map(|(_, route)| *route)
}

/// `canEmbedDashboardPagePanel`.
#[must_use]
pub fn can_embed_page_panel(key: Option<&str>) -> bool {
    page_panel(key).is_some()
}

#[path = "dashboard_part.rs"]
mod part;
pub use part::*;
