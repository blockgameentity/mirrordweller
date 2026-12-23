//! Tests moved out of `toolscatalog.rs` so both files stay inside the
//! 400-line cap.

use super::*;


#[test]
fn the_catalog_has_every_category_and_tool() {
    assert_eq!(TOOLS.len(), 30);
    // Keys are unique.
    let mut seen = std::collections::BTreeSet::new();
    for tool in &TOOLS {
        assert!(seen.insert(tool.key), "duplicate {}", tool.key);
    }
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
    assert!(tool("").is_none());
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

