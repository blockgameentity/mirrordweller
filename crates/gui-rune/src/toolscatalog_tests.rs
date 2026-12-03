//! Tests moved out of `toolscatalog.rs` so both files stay inside the
//! 400-line cap.

use super::*;


use serde_json::json;

#[test]
fn the_catalog_has_every_category_and_tool() {
    assert_eq!(CATEGORIES.len(), 8);
    assert_eq!(TOOLS.len(), 30);
    // Every tool belongs to a declared category, and every category has at
    // least one tool.
    for tool in &TOOLS {
        assert!(
            CATEGORIES.iter().any(|category| category.key == tool.category),
            "{}",
            tool.key
        );
        assert!(tool.title_key.contains('.'), "{}", tool.title_key);
    }
    for category in &CATEGORIES {
        assert!(!tools_in(category.key).is_empty(), "{}", category.key);
    }
    // Keys are unique.
    let mut seen = std::collections::BTreeSet::new();
    for tool in &TOOLS {
        assert!(seen.insert(tool.key), "duplicate {}", tool.key);
    }
    let sections = sections();
    assert_eq!(sections.len(), 8);
    let total: usize = sections.iter().map(|(_, tools)| tools.len()).sum();
    assert_eq!(total, TOOLS.len());
}

#[test]
fn routes_and_dialogs_keep_their_actions() {
    let gallery = tool("gallery").expect("defined");
    assert_eq!(gallery.action, Action::Route("gallery"));
    assert_eq!(gallery.required_capability, Some("screenshotCache"));
    let photos = tool("vrc-photos").expect("defined");
    assert_eq!(
        photos.action,
        Action::AppApi {
            method: "OpenVrcPhotosFolder",
            success_message_key: "message.file.folder_opened",
            error_message_key: "message.file.folder_missing",
        }
    );
    let launcher = tool("app-launcher").expect("defined");
    assert_eq!(launcher.required_capabilities, &["gameProcessMonitor", "gameLaunch"]);
    let launch = tool("launch-options").expect("defined");
    assert_eq!(launch.required_capability_mode, Some("supported"));
    assert_eq!(tool("nonsense"), None);
    assert_eq!(tool("").is_none(), true);
}

#[test]
fn legacy_keys_fold_to_their_tool() {
    assert_eq!(normalize_pinned_tool_key("auto-change-status"), "presence-room-rules");
    assert_eq!(normalize_pinned_tool_key("gallery"), "gallery");
    assert_eq!(tool("auto-change-status").expect("aliased").key, "presence-room-rules");
    assert_eq!(
        equivalent_nav_keys("auto-change-status"),
        vec!["tool-presence-room-rules", "tool-auto-change-status"]
    );
    assert_eq!(equivalent_nav_keys("gallery"), vec!["tool-gallery"]);
    assert!(is_tool_nav_key("tool-gallery"));
    assert!(!is_tool_nav_key("gallery"));
}

#[test]
fn quick_access_drops_unknown_and_duplicate_keys() {
    let keys = normalize_quick_access(&["gallery", "gallery", "nonsense", "auto-change-status", ""]);
    assert_eq!(keys, vec!["gallery", "presence-room-rules"]);
    assert!(normalize_quick_access(&[]).is_empty());
    assert_eq!(parse_quick_access("[\"gallery\",\"gallery\"]"), vec!["gallery"]);
    assert!(parse_quick_access("not json").is_empty());
    assert!(parse_quick_access("{}").is_empty());
    assert!(parse_quick_access("").is_empty());
    // The recent list keeps only the first three.
    let recent = normalize_recent(&["gallery", "inventory", "chatbox", "my-groups"]);
    assert_eq!(recent, vec!["gallery", "inventory", "chatbox"]);
}

#[test]
fn layout_keys_come_from_items_and_folders() {
    let layout = json!([
        { "type": "item", "key": "feed" },
        { "type": "folder", "items": ["a", { "key": "b" }] },
        { "type": "item" },
        "nonsense"
    ]);
    assert_eq!(collect_layout_keys(&layout), vec!["feed", "a", "b"]);
    assert!(collect_layout_keys(&json!({})).is_empty());
}

#[test]
fn a_nav_item_is_inserted_before_tools_or_appended() {
    let layout = json!([{ "type": "item", "key": "feed" }, { "type": "item", "key": "tools" }]);
    let next = insert_tool_nav_item(&layout, "tool-gallery");
    assert_eq!(collect_layout_keys(&next), vec!["feed", "tool-gallery", "tools"]);
    // Inserting twice changes nothing.
    let again = insert_tool_nav_item(&next, "tool-gallery");
    assert_eq!(collect_layout_keys(&again), vec!["feed", "tool-gallery", "tools"]);
    // With no tools entry the item goes last.
    let bare = json!([{ "type": "item", "key": "feed" }]);
    let next = insert_tool_nav_item(&bare, "tool-gallery");
    assert_eq!(collect_layout_keys(&next), vec!["feed", "tool-gallery"]);
    // A missing layout starts a new one.
    let next = insert_tool_nav_item(&json!(null), "tool-gallery");
    assert_eq!(collect_layout_keys(&next), vec!["tool-gallery"]);
}

#[test]
fn removing_a_nav_item_prunes_items_and_folders() {
    let layout = json!([
        { "type": "item", "key": "feed" },
        { "type": "item", "key": "tool-gallery" },
        { "type": "folder", "items": ["tool-gallery", { "key": "tool-inventory" }] }
    ]);
    let next = remove_tool_nav_item(&layout, &["tool-gallery"]);
    assert_eq!(collect_layout_keys(&next), vec!["feed", "tool-inventory"]);
    // An emptied folder goes with it.
    let next = remove_tool_nav_item(&layout, &["tool-gallery", "tool-inventory"]);
    assert_eq!(collect_layout_keys(&next), vec!["feed"]);
    assert_eq!(next.as_array().expect("array").len(), 1);
    assert!(remove_tool_nav_item(&json!(null), &["x"])
        .as_array()
        .expect("array")
        .is_empty());
}
