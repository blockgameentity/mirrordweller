//! Functions that take a path from the user and must check it before using it.

use crate::support::{function_body, workspace_file};

const GUI_RUNE_FEATURES_THEMES_LOCAL: &str = "crates/gui-rune/src/features/themes/local.rs";
const HOST_DESKTOP_CLIPBOARD: &str = "crates/host-desktop/src/clipboard.rs";
const HOST_DESKTOP_LOCAL_TEST_AVATARS: &str = "crates/host-desktop/src/local_test_avatars.rs";
const HOST_DESKTOP_SHELL_ACTIONS: &str = "crates/host-desktop/src/shell_actions.rs";
const OUTBOUND_ADAPTERS_SCREENSHOTS_SHARE: &str =
    "crates/outbound-adapters/src/screenshots/share.rs";
const RUNTIME_HOST_DESKTOP_DATA_DIR: &str = "crates/runtime-host-desktop/src/data_dir.rs";
const RUNTIME_HOST_DESKTOP_MEDIA: &str = "crates/runtime-host-desktop/src/media.rs";
const RUNTIME_HOST_DESKTOP_PROFILE_BACKUP: &str =
    "crates/runtime-host-desktop/src/profile_backup.rs";
const RUNTIME_HOST_DESKTOP_SCREENSHOT: &str = "crates/runtime-host-desktop/src/screenshot.rs";
const RUNTIME_HOST_DESKTOP_STATE_GAME: &str = "crates/runtime-host-desktop/src/state/game.rs";

/// (operation, file, function, the check its body has to make)
const GUARDED: &[(&str, &str, &str, &str)] = &[
    (
        "community_theme_load_local",
        GUI_RUNE_FEATURES_THEMES_LOCAL,
        "read",
        "ensure_host_read_allowed",
    ),
    (
        "copy_image_to_clipboard",
        HOST_DESKTOP_CLIPBOARD,
        "copy_image_to_clipboard",
        "validate_image_path",
    ),
    (
        "crop_all_prints",
        RUNTIME_HOST_DESKTOP_MEDIA,
        "crop_all_prints",
        "ensure_write_allowed",
    ),
    (
        "crop_print_image",
        RUNTIME_HOST_DESKTOP_MEDIA,
        "crop_print_image",
        "ensure_write_allowed",
    ),
    (
        "delete_screenshot_file",
        RUNTIME_HOST_DESKTOP_SCREENSHOT,
        "delete_file",
        "ensure_delete_allowed",
    ),
    (
        "export_screenshots_zip",
        RUNTIME_HOST_DESKTOP_SCREENSHOT,
        "plan_export",
        "ensure_managed_screenshot",
    ),
    (
        "get_file_base64",
        HOST_DESKTOP_SHELL_ACTIONS,
        "file_base64",
        "BASE64_READABLE_IMAGE_EXTENSIONS",
    ),
    (
        "get_screenshot_folder_images",
        RUNTIME_HOST_DESKTOP_SCREENSHOT,
        "folder_images",
        "photos_root",
    ),
    (
        "get_screenshot_share_facts",
        OUTBOUND_ADAPTERS_SCREENSHOTS_SHARE,
        "facts",
        "photos_root",
    ),
    (
        "get_screenshots_by_file_names",
        RUNTIME_HOST_DESKTOP_SCREENSHOT,
        "by_file_names",
        "photos_root",
    ),
    (
        "local_test_avatar_delete",
        HOST_DESKTOP_LOCAL_TEST_AVATARS,
        "delete_in",
        "validate_file_name",
    ),
    (
        "pick_random_screenshot_in_folder_tree",
        RUNTIME_HOST_DESKTOP_SCREENSHOT,
        "random_path_in_folder_tree",
        "photos_root",
    ),
    (
        "plan_data_dir_migration",
        RUNTIME_HOST_DESKTOP_DATA_DIR,
        "plan",
        "prepare_app_data_dir_migration_target",
    ),
    (
        "profile_backup_run_manual",
        RUNTIME_HOST_DESKTOP_PROFILE_BACKUP,
        "run_manual",
        "ensure_write_allowed",
    ),
    (
        "profile_restore_validate",
        RUNTIME_HOST_DESKTOP_PROFILE_BACKUP,
        "validate_restore",
        "ensure_read_allowed",
    ),
    (
        "request_data_dir_migration",
        RUNTIME_HOST_DESKTOP_DATA_DIR,
        "request_migration",
        "self.plan(",
    ),
    (
        "save_emoji_to_file",
        RUNTIME_HOST_DESKTOP_MEDIA,
        "save_ugc_category",
        "ensure_write_allowed",
    ),
    (
        "save_print_to_file",
        RUNTIME_HOST_DESKTOP_MEDIA,
        "save_ugc_category",
        "ensure_write_allowed",
    ),
    (
        "save_sticker_to_file",
        RUNTIME_HOST_DESKTOP_MEDIA,
        "save_ugc_category",
        "ensure_write_allowed",
    ),
    (
        "set_screenshot_favorite",
        RUNTIME_HOST_DESKTOP_SCREENSHOT,
        "set_favorite",
        "ensure_read_allowed",
    ),
    (
        "start_game_from_path",
        RUNTIME_HOST_DESKTOP_STATE_GAME,
        "start_game_from_path",
        "ensure_vrchat_launch_path_allowed",
    ),
];

fn guard_violation(source: &str, function: &str, guard: &str) -> Option<String> {
    match function_body(source, function) {
        Some(body) if body.contains(guard) => None,
        Some(_) => Some(format!("fn {function} no longer calls {guard}")),
        None => Some(format!("there is no fn {function}")),
    }
}

#[test]
fn functions_that_take_paths_check_them() {
    let violations: Vec<String> = GUARDED
        .iter()
        .filter_map(|(operation, file, function, guard)| {
            let source = std::fs::read_to_string(workspace_file(file)).expect("read guard source");
            guard_violation(&source, function, guard)
                .map(|violation| format!("{operation}: {file}: {violation}"))
        })
        .collect();
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn a_dropped_or_renamed_path_check_is_reported() {
    let source =
        "fn delete(path: &str) {\n    remove(path);\n}\nfn other() { ensure_delete_allowed(); }";
    assert!(guard_violation(source, "delete", "ensure_delete_allowed").is_some());
    assert!(guard_violation(source, "erase", "ensure_delete_allowed").is_some());
    assert!(guard_violation(source, "other", "ensure_delete_allowed").is_none());
}
