//! Tests moved out of `nav.rs` so both files stay inside the
//! 400-line cap.

use super::*;



#[test]
fn the_default_layout_matches_the_web_one() {
    let model = NavModel::default_model();
    let keys: Vec<String> = model
        .menu
        .iter()
        .map(|item| item.key.clone())
        .collect();
    assert_eq!(
        keys,
        vec![
            "feed",
            "friends-locations",
            "game-log",
            "instance-history",
            "player-list",
            "search",
            "browse-history",
            FOLDER_FAVORITES,
            FOLDER_SOCIAL,
            "notification",
            "my-avatars",
            "activity",
            "charts-mutual",
            "tools",
        ]
    );
    let favorites = model.menu.iter().find(|i| i.key == FOLDER_FAVORITES).expect("folder");
    let children: Vec<&str> = favorites.children.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(
        children,
        vec!["favorite-friends", "favorite-groups", "favorite-worlds", "favorite-avatars"]
    );
    let social = model.menu.iter().find(|i| i.key == FOLDER_SOCIAL).expect("folder");
    let children: Vec<&str> = social.children.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(children, vec!["friend-log", "friend-list", "moderation"]);
}

#[test]
fn tool_entries_are_hidden_until_the_layout_mentions_them() {
    let model = NavModel::default_model();
    for tool in [
        Route::Gallery,
        Route::Inventory,
        Route::ScreenshotMetadata,
        Route::VrchatLog,
        Route::Chatbox,
        Route::MyGroups,
        Route::GroupModeration,
    ] {
        assert!(model.entry_for(tool).is_none(), "{tool:?} is hidden by default");
    }
    assert!(model.entry_for(Route::Feed).is_some());
    // Settings and Themes are reached by chord, not from the sidebar.
    assert!(model.entry_for(Route::Settings).is_none());
    assert!(model.entry_for(Route::Themes).is_none());
    // A layout that names a tool brings it into the sidebar.
    let stored = json!([{ "type": "item", "key": "tool-gallery" }]);
    let model = NavModel::from_stored(Some(&stored), false);
    assert!(model.entry_for(Route::Gallery).is_some());
}

#[test]
fn a_stored_item_layout_is_honoured() {
    let stored = json!([
        { "type": "item", "key": "game-log" },
        { "type": "item", "key": "feed" }
    ]);
    let model = NavModel::from_stored(Some(&stored), false);
    // Stored order first, everything else appended afterwards.
    assert_eq!(model.menu[0].key, "game-log");
    assert_eq!(model.menu[1].key, "feed");
    assert!(model.menu.len() > 2);
}

#[test]
fn hidden_keys_are_dropped_and_tool_keys_cannot_be_hidden() {
    let stored = json!({
        "layout": [{ "type": "item", "key": "feed" }],
        "hiddenKeys": ["feed", "tool-gallery", "nonsense", "feed"]
    });
    let model = NavModel::from_stored(Some(&stored), false);
    // `feed` is a real definition, so hiding it is honoured (once, not twice).
    assert_eq!(model.hidden, vec!["feed".to_owned()]);
    assert!(model.entry_for(Route::Feed).is_none());
    // Tool keys are never hidden, and unknown keys are dropped.
    assert!(!model.hidden.iter().any(|k| k.starts_with("tool-")));
    assert!(!model.hidden.contains(&"nonsense".to_owned()));
}

#[test]
fn an_empty_folder_disappears_and_the_charts_folder_is_flattened() {
    let stored = json!([
        { "type": "folder", "id": "empty", "name": "Empty", "icon": "lucide:Folder", "items": ["not-a-key"] },
        {
            "type": "folder",
            "id": "default-folder-charts",
            "name": "Charts",
            "icon": "lucide:ChartBar",
            "items": ["charts-mutual"]
        }
    ]);
    let model = NavModel::from_stored(Some(&stored), false);
    assert!(model.menu.iter().all(|item| item.key != "empty"));
    // The charts folder is flattened to its single item.
    assert_eq!(model.menu[0].key, "charts-mutual");
}

#[test]
fn a_folder_item_can_override_its_icon() {
    let stored = json!([{
        "type": "folder",
        "id": "custom",
        "name": "Mine",
        "icon": "lucide:Star",
        "items": [{ "key": "feed", "icon": "lucide:Heart" }]
    }]);
    let model = NavModel::from_stored(Some(&stored), false);
    let folder = &model.menu[0];
    assert_eq!(folder.key, "custom");
    assert_eq!(folder.children[0].icon, "lucide:Heart");
    // The definition's own icon comes back once the override is gone.
    let stored = json!([{ "type": "folder", "id": "custom", "name": "Mine", "icon": "lucide:Star", "items": ["feed"] }]);
    let model = NavModel::from_stored(Some(&stored), false);
    assert_eq!(model.menu[0].children[0].icon, "lucide:Rss");
}

#[test]
fn unknown_icons_fall_back() {
    assert_eq!(normalize_icon(None, "lucide:Rss"), "lucide:Rss");
    assert_eq!(normalize_icon(Some("Rss"), "lucide:Circle"), "lucide:Rss");
    assert_eq!(normalize_icon(Some("lucide:RssIcon"), "lucide:Circle"), "lucide:Rss");
    assert_eq!(normalize_icon(Some("lucide:Nope"), "lucide:Heart"), "lucide:Heart");
    assert_eq!(normalize_icon(Some("lucide:Nope"), "lucide:AlsoNope"), "");
    assert_eq!(normalize_icon(Some("   "), "lucide:Folder"), "lucide:Folder");
}

#[test]
fn shortcut_positions_flatten_folders_and_stop_at_nine() {
    let model = NavModel::default_model();
    let positions = shortcut_entries(&model.menu);
    assert_eq!(positions.len(), 9);
    assert_eq!(positions[0].0, 1);
    assert_eq!(positions[0].1.key, "feed");
    // Positions 8 and 9 reach into the favorites folder.
    assert_eq!(positions[7].1.key, "favorite-friends");
    assert_eq!(positions[8].1.key, "favorite-groups");
}

#[test]
fn a_custom_folder_is_written_back_and_reread() {
    let stored = json!([{
        "type": "folder",
        "id": "custom",
        "name": "Mine",
        "nameKey": "nav_tooltip.favorites",
        "icon": "lucide:Star",
        "items": [{ "key": "feed", "icon": "lucide:Heart" }]
    }]);
    let model = NavModel::from_stored(Some(&stored), false);
    let json = model.to_json();
    let round_tripped = NavModel::from_stored(Some(&json), false);
    assert_eq!(round_tripped.menu, model.menu);
    assert_eq!(round_tripped.hidden, model.hidden);
}

#[test]
fn the_notification_entry_can_be_pruned() {
    let model = NavModel::from_stored(None, true);
    assert!(model.entry_for(Route::Notification).is_none());
    let model = NavModel::from_stored(None, false);
    assert!(model.entry_for(Route::Notification).is_some());
}

#[test]
fn malformed_stored_values_fall_back_to_the_default() {
    for stored in [json!("nonsense"), json!(42), json!({ "layout": "nope" }), Value::Null] {
        let model = NavModel::from_stored(Some(&stored), false);
        assert_eq!(model.menu[0].key, "feed", "{stored}");
        assert!(model.hidden.is_empty());
    }
}

#[test]
fn every_route_the_layout_can_show_resolves() {
    let model = NavModel::default_model();
    for route in model.routes() {
        assert!(model.entry_for(route).is_some(), "{route:?}");
    }
    // Every definition key is unique.
    let mut seen = std::collections::BTreeSet::new();
    for definition in DEFINITIONS {
        assert!(seen.insert(definition.key), "duplicate {}", definition.key);
        assert!(KNOWN_ICONS.contains(&icon_name(Some(definition.icon)).as_str()), "{}", definition.icon);
    }
}
