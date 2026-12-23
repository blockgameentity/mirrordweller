//! Tests moved out of `searchpage.rs` so both files stay inside the
//! 400-line cap.

use super::*;

#[test]
fn bio_symbols_fold_back_to_ascii() {
    // Each lookalike folds to the character it stands in for.
    assert_eq!(replace_bio_symbols("＠＃＄"), "@#$");
    assert_eq!(replace_bio_symbols("ａ"), "ａ", "fullwidth letters are not in the table");
    // Runs of spaces collapse and trailing space goes.
    assert_eq!(replace_bio_symbols("a    b   "), "a b");
    assert_eq!(replace_bio_symbols(""), "");
    // An unrecognised character is left alone.
    assert_eq!(replace_bio_symbols("plain text"), "plain text");
    assert_eq!(replace_bio_symbols("∗"), "*");
}

#[test]
fn the_world_request_follows_the_category() {
    let category = WorldCategory {
        index: Some("1".into()),
        sort_heading: Some("trending".into()),
        sort_order: None,
        sort_ownership: None,
        tag: None,
    };
    let request = world_request("pug", Some(&category), false, 10, 0);
    assert_eq!(request["categoryIndex"], json!("1"));
    assert_eq!(request["params"]["sort"], json!("popularity"));
    assert_eq!(request["params"]["featured"], json!(false));
    assert_eq!(request["params"]["order"], json!("descending"));
    // Without Community Labs the tag is pinned to approved worlds.
    assert_eq!(request["params"]["tag"], json!("system_approved"));
    // Community Labs on and no tag means no tag at all.
    let request = world_request("pug", Some(&category), true, 20, 40);
    assert!(request["params"].get("tag").is_none());
    assert_eq!(request["params"]["n"], json!(20));
    assert_eq!(request["params"]["offset"], json!(40));
}

#[test]
fn a_free_world_search_carries_the_text_and_a_tag_composes() {
    let request = world_request("  ＠home  ", None, false, 10, 0);
    assert_eq!(request["params"]["sort"], json!("relevance"));
    // Leading space survives: the web build only trims the right edge.
    assert_eq!(request["params"]["search"], json!(" @home"));
    assert_eq!(request["categoryIndex"], Value::Null);
    // A category tag joins the Labs filter with a comma.
    let category = WorldCategory {
        tag: Some("chill".into()),
        ..WorldCategory::default()
    };
    let request = world_request("x", Some(&category), false, 10, 0);
    assert_eq!(request["params"]["tag"], json!("chill,system_approved"));
}

#[test]
fn the_other_three_requests_carry_their_fields() {
    let group = group_request("  ＠clan ", 10, 5);
    assert_eq!(group["params"]["query"], json!(" @clan"));
    assert_eq!(group["params"]["offset"], json!(5));
    let user = user_request("ada", true, 10, 0);
    assert_eq!(user["params"]["sort"], json!("last_login"));
    assert_eq!(user["params"]["customFields"], json!("displayName"));
    let user = user_request("ada", false, 10, 0);
    assert_eq!(user["params"]["sort"], json!("relevance"));
}

