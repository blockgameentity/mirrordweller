use super::*;

/// `DASHBOARD_STORAGE_KEY`.
pub const STORAGE_KEY: &str = "VRCX_dashboardConfigs";
/// `DEFAULT_DASHBOARD_ICON`.
pub const DEFAULT_ICON: &str = "lucide:LayoutDashboard";
/// `DASHBOARD_BLOCKED_PANEL_KEYS`: the page panels the picker refuses.
pub static BLOCKED_PANEL_KEYS: [&str; 3] = ["friend-list", "moderation", "tools"];

/// `DashboardPanelDefinition`: one entry of the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Panel {
    pub key: &'static str,
    /// `widget` or `page`.
    pub category: &'static str,
    pub label_key: &'static str,
    pub description_key: Option<&'static str>,
    pub path: &'static str,
}

/// `DASHBOARD_WIDGET_DEFINITIONS`, with their default configs.
pub static WIDGETS: [Panel; 3] = [
    Panel {
        key: "widget:feed",
        category: "widget",
        label_key: "dashboard.registry.feed_widget",
        description_key: Some("dashboard.registry.compact_feed_widget_configuration"),
        path: "/feed",
    },
    Panel {
        key: "widget:game-log",
        category: "widget",
        label_key: "dashboard.registry.game_log_widget",
        description_key: Some("dashboard.registry.compact_game_log_widget_configuration"),
        path: "/game-log",
    },
    Panel {
        key: "widget:instance",
        category: "widget",
        label_key: "dashboard.registry.instance_widget",
        description_key: Some("dashboard.registry.compact_in_game_status_widget_configuration"),
        path: "/player-list",
    },
];

/// The default config each widget starts with.
#[must_use]
pub fn default_widget_config(key: &str) -> Value {
    match key {
        "widget:feed" | "widget:game-log" => json!({ "filters": [] }),
        "widget:instance" => json!({ "columns": INSTANCE_DEFAULT_COLUMNS }),
        _ => json!({}),
    }
}

/// `DASHBOARD_PAGE_DEFINITIONS`.
pub static PAGES: [Panel; 16] = [
    Panel { key: "feed", category: "page", label_key: "dashboard.registry.feed", description_key: Some("dashboard.registry.feed_table_page"), path: "/feed" },
    Panel { key: "friends-locations", category: "page", label_key: "dashboard.registry.friend_locations", description_key: Some("dashboard.registry.live_friend_location_board"), path: "/friends-locations" },
    Panel { key: "game-log", category: "page", label_key: "dashboard.registry.game_log", description_key: Some("dashboard.registry.game_log_table_page"), path: "/game-log" },
    Panel { key: "player-list", category: "page", label_key: "dashboard.registry.current_players", description_key: Some("dashboard.registry.current_instance_player_page"), path: "/player-list" },
    Panel { key: "search", category: "page", label_key: "dashboard.registry.search", description_key: Some("dashboard.registry.search_worlds_and_groups"), path: "/search" },
    Panel { key: "favorite-friends", category: "page", label_key: "dashboard.registry.favorite_friends", description_key: Some("dashboard.registry.favorite_friends_page"), path: "/favorites/friends" },
    Panel { key: "favorite-groups", category: "page", label_key: "saved_group_favorites.title", description_key: Some("saved_group_favorites.description"), path: "/favorites/groups" },
    Panel { key: "favorite-worlds", category: "page", label_key: "dashboard.registry.favorite_worlds", description_key: Some("dashboard.registry.favorite_worlds_page"), path: "/favorites/worlds" },
    Panel { key: "favorite-avatars", category: "page", label_key: "dashboard.registry.favorite_avatars", description_key: Some("dashboard.registry.favorite_avatars_page"), path: "/favorites/avatars" },
    Panel { key: "friend-log", category: "page", label_key: "dashboard.registry.friend_history", description_key: Some("dashboard.registry.friend_history_table_page"), path: "/social/friend-log" },
    Panel { key: "friend-list", category: "page", label_key: "dashboard.registry.friends", description_key: Some("dashboard.registry.friend_management_page"), path: "/social/friend-list" },
    Panel { key: "moderation", category: "page", label_key: "dashboard.registry.moderation", description_key: Some("dashboard.registry.moderation_table_page"), path: "/social/moderation" },
    Panel { key: "notification", category: "page", label_key: "dashboard.registry.notification_center", description_key: Some("dashboard.registry.notification_center_page"), path: "/notification" },
    Panel { key: "my-avatars", category: "page", label_key: "dashboard.registry.my_avatars", description_key: Some("dashboard.registry.avatar_collection_page"), path: "/my-avatars" },
    Panel { key: "vrchat-log", category: "page", label_key: "dashboard.registry.vrchat_log", description_key: Some("dashboard.registry.vrchat_log_page"), path: "/tools/vrchat-log" },
    Panel { key: "tools", category: "page", label_key: "dashboard.registry.tools", description_key: Some("dashboard.registry.tools_launcher_page"), path: "/tools" },
];

/// `getDashboardPanelDefinition`: the definition for a key, after the legacy
/// aliases, or `None`.
#[must_use]
pub fn definition(key: Option<&str>) -> Option<&'static Panel> {
    let key = normalize_panel_key(key);
    if key.is_empty() {
        return None;
    }
    WIDGETS
        .iter()
        .chain(PAGES.iter())
        .find(|panel| panel.key == key)
}

/// `DASHBOARD_SELECTABLE_PAGE_DEFINITIONS`: the pages the picker offers.
#[must_use]
pub fn selectable_pages() -> Vec<&'static Panel> {
    PAGES
        .iter()
        .filter(|panel| !BLOCKED_PANEL_KEYS.contains(&panel.key))
        .collect()
}

/// `DASHBOARD_INSTANCE_WIDGET_COLUMN_DEFINITIONS`: the instance widget's
/// columns and their label keys, with `displayName` required.
pub static INSTANCE_COLUMN_DEFINITIONS: [(&str, &str, bool); 7] = [
    ("icon", "dashboard.registry.icon", false),
    ("displayName", "dashboard.registry.display_name", true),
    ("rank", "dashboard.registry.rank", false),
    ("timer", "dashboard.registry.timer", false),
    ("platform", "dashboard.registry.platform", false),
    ("language", "dashboard.registry.language", false),
    ("status", "dashboard.registry.status", false),
];

/// `createDashboardPanelValue`: a widget becomes its key and default config, a
/// page its key, and `__none__` or an empty key nothing.
#[must_use]
pub fn panel_value(key: Option<&str>) -> Option<Value> {
    let key = normalize_panel_key(key);
    if key.is_empty() || key == "__none__" {
        return None;
    }
    match definition(Some(&key)) {
        Some(panel) if panel.category == "widget" => {
            Some(widget_panel_value(panel.key, &default_widget_config(panel.key)))
        }
        Some(panel) => Some(Value::String(panel.key.to_owned())),
        None => Some(Value::String(key)),
    }
}

#[cfg(test)]
#[path = "dashboard_tests.rs"]
mod tests;
