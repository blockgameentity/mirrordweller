//! Tests moved out of `searchpage.rs` so both files stay inside the
//! 400-line cap.

use super::*;



#[test]
fn tabs_round_trip_and_hot_has_no_kind() {
    for tab in PageTab::ALL {
        assert_eq!(PageTab::parse(tab.key()), tab);
    }
    assert_eq!(PageTab::parse("nonsense"), PageTab::Kind(Tab::User));
    assert_eq!(PageTab::parse(""), PageTab::Kind(Tab::User));
    assert!(PageTab::Hot.kind().is_none());
    assert_eq!(PageTab::Kind(Tab::Group).kind(), Some(Tab::Group));
    assert_eq!(PageTab::ALL.len(), 5);
}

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
    let avatar = avatar_request("fox", "provider", 3);
    assert_eq!(avatar["provider"], json!("provider"));
    assert_eq!(avatar["query"], json!("fox"));
    assert_eq!(avatar["offset"], json!(3));
    let user = user_request("ada", true, 10, 0);
    assert_eq!(user["params"]["sort"], json!("last_login"));
    assert_eq!(user["params"]["customFields"], json!("displayName"));
    let user = user_request("ada", false, 10, 0);
    assert_eq!(user["params"]["sort"], json!("relevance"));
}

#[test]
fn rows_filter_on_the_query() {
    let rows = vec![
        ResultRow { id: "u1".into(), name: "Ada".into(), ..ResultRow::default() },
        ResultRow { id: "u2".into(), name: "Bo".into(), ..ResultRow::default() },
    ];
    assert_eq!(filter_rows(&rows, "").len(), 2);
    assert_eq!(filter_rows(&rows, "a").len(), 1);
    assert_eq!(filter_rows(&rows, "  ADA ")[0].id, "u1");
    assert!(filter_rows(&rows, "zzz").is_empty());
    assert!(filter_rows(&[], "a").is_empty());
}

#[test]
fn the_page_draws_its_panels() {
    use crate::theme;
    let p = theme::palette(true);
    let mut state = crate::State::default();
    // The control band plus the landing empty state.
    assert_eq!(page(&state, &p).len(), 2);
    state.search_query.text = "ada".into();
    state.search_searched = true;
    // Searched but nothing to show: still the two rows.
    assert_eq!(page(&state, &p).len(), 2);
    state.search_results = vec![ResultRow {
        id: "u1".into(),
        name: "Ada".into(),
        meta: "Trusted".into(),
        description: "Hi".into(),
        occupants: 0,
    }];
    // The band, the list and the pagination row.
    assert_eq!(page(&state, &p).len(), 3);
    // Each tab draws.
    for tab in PageTab::ALL {
        state.search_page_tab = tab.key().to_owned();
        let rows = page(&state, &p);
        assert!(rows.len() >= 2, "{}", tab.key());
    }
    // The hot tab does not depend on having searched.
    state.search_page_tab = HOT.into();
    state.search_searched = false;
    assert_eq!(page(&state, &p).len(), 2);
}
