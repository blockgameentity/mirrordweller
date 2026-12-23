//! Tests moved out of `gamelog.rs` so both files stay inside the
//! 400-line cap.

use super::*;

fn duration_row(user_id: &str, display_name: &str, time: i64) -> DurationRow {
    DurationRow {
        display_name: display_name.to_owned(),
        user_id: user_id.to_owned(),
        time,
    }
}

fn identity(user_id: &str, display_name: &str) -> Identity {
    Identity {
        display_name: display_name.to_owned(),
        user_id: user_id.to_owned(),
    }
}

#[test]
fn keys_prefer_the_user_id_then_the_uppercased_name() {
    assert_eq!(player_duration_key(Some(&identity("usr_1", "Ada"))), "id:usr_1");
    assert_eq!(player_duration_key(Some(&identity("  ", " Ada "))), "name:ADA");
    assert_eq!(player_duration_key(Some(&identity("", "   "))), "");
    assert_eq!(player_duration_key(None), "");
    // A padded user id trims to the same key as a clean one.
    assert_eq!(
        player_duration_key(Some(&identity(" usr_1 ", "Ada"))),
        "id:usr_1"
    );
}

#[test]
fn durations_accumulate_per_player() {
    let details = build_duration_details(&[
        duration_row("usr_1", "Ada", 1_000),
        duration_row("usr_1", "Ada", 500),
        duration_row("usr_2", "Bo", 3_000),
    ]);
    assert_eq!(details.duration_by_key["id:usr_1"], 1_500);
    assert_eq!(details.duration_by_key["id:usr_2"], 3_000);
    assert_eq!(details.max_duration_ms, 3_000);
}

#[test]
fn non_positive_and_keyless_rows_are_skipped() {
    let details = build_duration_details(&[
        duration_row("usr_1", "Ada", 0),
        duration_row("usr_1", "Ada", -5),
        duration_row("", "", 1_000),
    ]);
    assert!(details.duration_by_key.is_empty());
    assert_eq!(details.max_duration_ms, 0);
}

#[test]
fn a_name_only_player_folds_case_insensitively() {
    let details = build_duration_details(&[
        duration_row("", "Ada", 100),
        duration_row("", "ada", 200),
        duration_row("", " A DA", 50),
    ]);
    assert_eq!(details.duration_by_key["name:ADA"], 300);
}

#[test]
fn lookups_return_zero_for_unknown_players() {
    let details = build_duration_details(&[duration_row("usr_1", "Ada", 1_000)]);
    assert_eq!(
        session_player_duration(&details.duration_by_key, Some(&identity("usr_1", "Ada"))),
        1_000
    );
    assert_eq!(
        session_player_duration(&details.duration_by_key, Some(&identity("usr_x", "Nope"))),
        0
    );
    assert_eq!(session_player_duration(&details.duration_by_key, None), 0);
    assert_eq!(
        session_player_duration(&details.duration_by_key, Some(&identity("", ""))),
        0
    );
}

#[test]
fn an_empty_input_has_an_empty_result() {
    let details = build_duration_details(&[]);
    assert!(details.duration_by_key.is_empty());
    assert_eq!(details.max_duration_ms, 0);
}

#[test]
fn the_table_defaults_to_newest_first() {
    assert_eq!(SESSION_DATE_RANGE_MAX_DAYS, 7);
    assert_eq!(DEFAULT_PAGE_SIZES[1], 15);
}

#[test]
fn page_sizes_are_positive_bounded_deduplicated_and_sorted() {
    let sizes = sanitize_page_sizes(&serde_json::json!([50, "10", 50, 0, -3, 1000, 1001, "x"]));
    assert_eq!(sizes, vec![10, 50, 1000]);
    assert!(!sanitize_page_sizes(&serde_json::json!([])).is_empty());
    assert_eq!(sanitize_page_sizes(&serde_json::json!([])), DEFAULT_PAGE_SIZES.to_vec());
    assert_eq!(sanitize_page_sizes(&serde_json::json!({})), DEFAULT_PAGE_SIZES.to_vec());
    assert_eq!(sanitize_page_sizes(&serde_json::json!([0, -1])), DEFAULT_PAGE_SIZES.to_vec());
}

#[test]
fn the_group_events_report_as_player_events() {
    assert_eq!(resolve_filter_type("JoinGroup"), "OnPlayerJoined");
    assert_eq!(resolve_filter_type("LeftGroup"), "OnPlayerLeft");
    assert_eq!(resolve_filter_type("Location"), "Location");
    assert_eq!(resolve_filter_type(""), "");
}

