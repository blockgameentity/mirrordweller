//! Tests moved out of `dashboard.rs` so both files stay inside the
//! 400-line cap.

use super::*;



#[test]
fn a_config_is_read_only_from_an_object_panel() {
    let panel = json!({ "key": "widget:feed", "config": { "filters": [] } });
    assert_eq!(panel_config(Some(&panel)).len(), 1);
    assert!(panel_config(Some(&json!("feed"))).is_empty());
    assert!(panel_config(None).is_empty());
    assert!(panel_config(Some(&json!({ "config": "nope" }))).is_empty());
    assert!(panel_config(Some(&json!([1, 2]))).is_empty());
}

#[test]
fn cloning_a_config_deep_copies() {
    let config = json!({ "filters": ["gps"], "nested": { "a": [1] } });
    let cloned = clone_config(&config);
    assert_eq!(Value::Object(cloned.clone()), config);
    // Non-objects clone to empty.
    assert!(clone_config(&json!(42)).is_empty());
    assert!(clone_config(&json!([1])).is_empty());
}

#[test]
fn a_widget_panel_value_carries_its_config() {
    let value = widget_panel_value("widget:feed", &json!({ "filters": ["gps"] }));
    assert_eq!(value["key"], json!("widget:feed"));
    assert_eq!(value["config"]["filters"], json!(["gps"]));
}

#[test]
fn an_empty_filter_list_means_everything_is_active() {
    assert!(filter_active(None, "gps"));
    assert!(filter_active(Some(&json!({ "filters": [] })), "gps"));
    let config = json!({ "filters": ["gps"] });
    assert!(filter_active(Some(&config), "gps"));
    assert!(!filter_active(Some(&config), "online"));
    assert!(filter_list(None).is_empty());
}

#[test]
fn toggling_from_empty_excludes_the_filter() {
    let next = next_filter_config(&json!({}), "gps", FILTER_TYPES);
    let filters: Vec<&str> = next["filters"]
        .as_array()
        .expect("array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(!filters.contains(&"gps"));
    assert_eq!(filters.len(), FILTER_TYPES.len() - 1);
}

#[test]
fn toggling_an_active_filter_removes_it_and_an_empty_result_stays_empty() {
    let config = json!({ "filters": ["gps", "online"] });
    let next = next_filter_config(&config, "gps", FILTER_TYPES);
    assert_eq!(next["filters"], json!(["online"]));
    // Removing the last one clears the list.
    let single = json!({ "filters": ["gps"] });
    let next = next_filter_config(&single, "gps", FILTER_TYPES);
    assert_eq!(next["filters"], json!([]));
}

#[test]
fn selecting_every_filter_clears_the_list() {
    let all_but_one: Vec<Value> = FILTER_TYPES[..FILTER_TYPES.len() - 1]
        .iter()
        .map(|t| json!(t))
        .collect();
    let config = json!({ "filters": all_but_one });
    let next = next_filter_config(&config, FILTER_TYPES[FILTER_TYPES.len() - 1], FILTER_TYPES);
    assert_eq!(next["filters"], json!([]));
}

#[test]
fn instance_columns_are_sanitised() {
    // Defaults when unset.
    assert_eq!(
        instance_columns(None),
        vec!["icon", "displayName", "timer"]
    );
    // displayName is forced to the front.
    let config = json!({ "columns": ["icon", "timer"] });
    assert_eq!(instance_columns(Some(&config)), vec!["displayName", "icon", "timer"]);
    // Duplicates and non-strings are dropped; order is preserved.
    let config = json!({ "columns": ["timer", "timer", 7, "", "rank"] });
    assert_eq!(instance_columns(Some(&config)), vec!["displayName", "timer", "rank"]);
    // An all-invalid list reads back as the defaults.
    let config = json!({ "columns": [1, 2] });
    assert_eq!(instance_columns(Some(&config)), vec!["displayName"]);
}

#[test]
fn only_known_columns_survive_for_the_editor() {
    let config = json!({ "columns": ["icon", "custom", "rank"] });
    assert_eq!(
        known_instance_columns(Some(&config)),
        vec!["displayName", "icon", "rank"]
    );
    // Everything unknown leaves just the required column.
    let config = json!({ "columns": ["custom"] });
    assert_eq!(known_instance_columns(Some(&config)), vec!["displayName"]);
}

#[test]
fn toggling_a_column_appends_or_removes_it_and_keeps_unknowns_last() {
    let config = json!({ "columns": ["icon", "displayName", "custom"] });
    let next = next_instance_column_config(&config, "rank");
    // displayName is already present, so it keeps its stored position; the
    // new column goes after the known ones and unknown columns stay last.
    assert_eq!(next["columns"], json!(["icon", "displayName", "rank", "custom"]));

    let next = next_instance_column_config(&config, "icon");
    assert_eq!(next["columns"], json!(["displayName", "custom"]));

    // displayName cannot be toggled.
    let next = next_instance_column_config(&config, "displayName");
    assert_eq!(next["columns"], config["columns"]);

    // Removing everything known keeps the required column.
    let single = json!({ "columns": ["displayName", "icon"] });
    let next = next_instance_column_config(&single, "icon");
    assert_eq!(next["columns"], json!(["displayName"]));
}

#[test]
fn panel_keys_resolve_and_alias() {
    assert_eq!(resolve_panel_key(Some(&json!("feed"))), Some("feed".into()));
    assert_eq!(
        resolve_panel_key(Some(&json!({ "key": "widget:feed" }))),
        Some("widget:feed".into())
    );
    assert_eq!(resolve_panel_key(None), None);
    assert_eq!(resolve_panel_key(Some(&json!(42))), None);
    assert_eq!(resolve_panel_key(Some(&json!({ "key": 7 }))), None);

    assert_eq!(normalize_panel_key(Some("social/friend-log")), "friend-log");
    assert_eq!(normalize_panel_key(Some("social/moderation")), "moderation");
    assert_eq!(normalize_panel_key(Some("  feed  ")), "feed");
    assert_eq!(normalize_panel_key(None), "");
    assert_eq!(normalize_panel_key(Some("")), "");
}

#[test]
fn row_keys_prefer_the_id_and_hash_the_rest() {
    let row = json!({ "id": "  row_1  ", "direction": "horizontal", "panels": ["feed"] });
    assert_eq!(row_key(Some(&row)), "row_1");
    // A blank id falls through to the hash.
    let row = json!({ "id": "   ", "direction": "vertical", "panels": ["feed"] });
    let key = row_key(Some(&row));
    assert!(key.starts_with("legacy-"), "{key}");
    // The hash is stable and direction-sensitive.
    let horizontal = json!({ "direction": "horizontal", "panels": ["feed"] });
    let vertical = json!({ "direction": "vertical", "panels": ["feed"] });
    assert_eq!(row_key(Some(&horizontal)), row_key(Some(&horizontal)));
    assert_ne!(row_key(Some(&horizontal)), row_key(Some(&vertical)));
    // Object panels contribute their key.
    let with_object = json!({ "panels": [{ "key": "widget:feed" }] });
    let as_string = json!({ "panels": ["widget:feed"] });
    assert_eq!(row_key(Some(&with_object)), row_key(Some(&as_string)));
    // No row at all still produces a stable key.
    assert!(row_key(None).starts_with("legacy-"));
}

#[test]
fn base36_matches_javascript() {
    assert_eq!(to_base36(0), "0");
    assert_eq!(to_base36(35), "z");
    assert_eq!(to_base36(36), "10");
    assert_eq!(to_base36(1295), "zz");
    assert_eq!(to_base36(u32::MAX), "1z141z3");
}

#[test]
fn the_label_keys_are_the_web_strings() {
    assert_eq!(SELECT_OPTION_LABEL_KEYS[0], "view.dashboard.dynamic.widget_value");
    assert_eq!(SELECT_OPTION_LABEL_KEYS[1], "view.dashboard.dynamic.page_value");
    assert_eq!(SELECT_OPTION_LABEL_KEYS[2], "view.dashboard.dynamic.existing_value");
    assert_eq!(INSTANCE_COLUMN_KEYS.len(), 7);
    assert!(INSTANCE_COLUMN_KEYS.contains(&"displayName"));
}
#[test]
fn the_registry_has_every_widget_and_page() {
    assert_eq!(WIDGETS.len(), 3);
    assert_eq!(PAGES.len(), 16);
    assert!(WIDGETS.iter().all(|panel| panel.category == "widget"));
    assert!(PAGES.iter().all(|panel| panel.category == "page"));
    // Every key is unique across both groups.
    let mut seen = std::collections::BTreeSet::new();
    for panel in WIDGETS.iter().chain(PAGES.iter()) {
        assert!(seen.insert(panel.key), "duplicate {}", panel.key);
        assert!(panel.path.starts_with('/'), "{}", panel.key);
    }
    assert_eq!(STORAGE_KEY, "VRCX_dashboardConfigs");
    assert_eq!(NAV_KEY_PREFIX, "dashboard-");
    assert_eq!(DEFAULT_ICON, "lucide:LayoutDashboard");
}

#[test]
fn blocked_pages_are_not_selectable() {
    let selectable = selectable_pages();
    assert_eq!(selectable.len(), PAGES.len() - 3);
    for key in BLOCKED_PANEL_KEYS {
        assert!(!selectable.iter().any(|panel| panel.key == key), "{key}");
        assert!(definition(Some(key)).is_some(), "still a definition");
    }
    // The favourite groups page is the one the picker shows but the
    // dashboard does not embed.
    assert!(selectable.iter().any(|panel| panel.key == "favorite-groups"));
}

#[test]
fn definitions_resolve_after_the_legacy_aliases() {
    assert_eq!(definition(Some("friend-log")).expect("page").path, "/social/friend-log");
    assert_eq!(
        definition(Some("social/friend-log")).expect("aliased").key,
        "friend-log"
    );
    assert_eq!(
        definition(Some("social/moderation")).expect("aliased").key,
        "moderation"
    );
    assert_eq!(definition(Some("widget:instance")).expect("widget").category, "widget");
    assert!(definition(Some("nope")).is_none());
    assert!(definition(Some("")).is_none());
    assert!(definition(None).is_none());
    assert!(definition(Some("  ")).is_none());
}

#[test]
fn labels_and_descriptions_fall_back() {
    assert_eq!(panel_label(Some("feed")), "dashboard.registry.feed");
    assert_eq!(
        panel_description(Some("feed")),
        "dashboard.registry.feed_table_page"
    );
    // An unknown key is its own label and description.
    assert_eq!(panel_label(Some("nope")), "nope");
    assert_eq!(panel_description(Some("nope")), "nope");
    // Aliases normalise before the lookup.
    assert_eq!(panel_label(Some("social/friend-list")), "dashboard.registry.friends");
    assert_eq!(column_label("displayName"), "dashboard.registry.display_name");
    assert_eq!(column_label("nope"), "nope");
}

#[test]
fn a_panel_value_defaults_a_widget() {
    let widget = panel_value(Some("widget:feed")).expect("widget");
    assert_eq!(widget["key"], json!("widget:feed"));
    assert_eq!(widget["config"]["filters"], json!([]));
    let instance = panel_value(Some("widget:instance")).expect("widget");
    assert_eq!(instance["config"]["columns"], json!(["icon", "displayName", "timer"]));
    // A page is just its key, and the aliases normalise.
    assert_eq!(panel_value(Some("feed")), Some(json!("feed")));
    assert_eq!(panel_value(Some("social/friend-log")), Some(json!("friend-log")));
    // Nothing is nothing, and an unknown key passes through.
    assert!(panel_value(Some("__none__")).is_none());
    assert!(panel_value(Some("")).is_none());
    assert!(panel_value(None).is_none());
    assert_eq!(panel_value(Some("unknown")), Some(json!("unknown")));
    assert_eq!(default_widget_config("nope"), json!({}));
}

#[test]
fn a_preview_knows_whether_it_takes_config_changes() {
    let metrics = PageMetrics { friend_count: 3, ..PageMetrics::default() };
    let widget = preview_props(Some(&json!({ "key": "widget:feed", "config": { "filters": ["gps"] } })), metrics);
    assert_eq!(widget.panel_key, "widget:feed");
    assert_eq!(widget.definition_key, "widget:feed");
    assert_eq!(widget.category, "widget");
    assert_eq!(widget.config.get("filters"), Some(&json!(["gps"])));
    assert_eq!(widget.page_metrics.friend_count, 3);
    assert!(widget.accepts_config_change());
    let rebound = widget.config_change(&json!({ "filters": ["online"] })).expect("widget value");
    assert_eq!(rebound["config"]["filters"], json!(["online"]));
    // A page panel never rebuilds from a config change.
    let page = preview_props(Some(&json!("feed")), metrics);
    assert_eq!(page.category, "page");
    assert!(!page.accepts_config_change());
    assert!(page.config_change(&json!({})).is_none());
    // An unknown panel is treated as a widget with no definition.
    let odd = preview_props(Some(&json!("nope")), metrics);
    assert_eq!(odd.definition_key, "nope");
    assert!(odd.accepts_config_change());
    // No panel at all yields an empty key.
    let none = preview_props(None, metrics);
    assert!(none.panel_key.is_empty());
}

#[test]
fn page_panels_map_their_aliases() {
    use crate::Route;
    assert_eq!(page_panel(Some("feed")), Some(Route::Feed));
    assert_eq!(page_panel(Some(" favorite-worlds ")), Some(Route::FavoriteWorlds));
    // The social and short aliases reach the same page.
    assert_eq!(page_panel(Some("social/friend-log")), Some(Route::FriendLog));
    assert_eq!(page_panel(Some("friend-log")), Some(Route::FriendLog));
    assert_eq!(page_panel(Some("social/moderation")), Some(Route::Moderation));
    assert_eq!(page_panel(Some("moderation")), Some(Route::Moderation));
    assert_eq!(page_panel(Some("friend-list")), Some(Route::FriendList));
    // Unknown, blank and absent keys embed nothing.
    assert_eq!(page_panel(Some("favorite-groups")), None);
    assert_eq!(page_panel(Some("")), None);
    assert_eq!(page_panel(Some("   ")), None);
    assert_eq!(page_panel(None), None);
    assert!(can_embed_page_panel(Some("tools")));
    assert!(!can_embed_page_panel(Some("nope")));
    assert_eq!(PAGE_PANELS.len(), 18);
}
