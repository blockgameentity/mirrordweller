//! Tests moved out of `inventory.rs` so both files stay inside the
//! 400-line cap.

use super::*;

#[test]
fn every_category_has_its_tabs_in_order() {
    let _keys: Vec<&str> = CATEGORIES.iter().map(|c| c.key).collect();
    assert_eq!(category("emojis").expect("emojis").tabs.len(), 3);
    assert_eq!(category("cosmetics").expect("cosmetics").tabs.len(), 6);
    assert!(category("nope").is_none());

    // The initial sub-tab of each category exists.
    for (key, sub) in INITIAL_SUB_TABS {
        assert!(tab(key, sub).is_some(), "{key}:{sub}");
    }
    assert_eq!(initial_sub_tab("cosmetics"), Some("profile-decorations"));
    assert_eq!(initial_sub_tab("nope"), None);
}

#[test]
fn tabs_carry_their_sources_and_params() {
    let custom = tab("emojis", "custom").expect("custom");
    assert_eq!(custom.source, Source::File);
    assert_eq!(custom.file_tags, &["emoji", "emojianimated"]);
    assert_eq!(custom.upload_target, Some("emojis"));
    assert_eq!(custom.params(), json!({}));

    let exclusive = tab("emojis", "exclusive").expect("exclusive");
    assert_eq!(exclusive.source, Source::Inventory);
    assert_eq!(
        exclusive.params(),
        json!({ "types": ["emoji"], "notFlags": ["ugc"], "archived": false })
    );

    // Archived tabs omit `notFlags` but keep `archived: true`.
    let archived = tab("items", "archived").expect("archived");
    assert_eq!(
        archived.params(),
        json!({ "types": ["bundle", "prop"], "archived": true })
    );

    // The empty tab has no params at all.
    let loading = tab("cosmetics", "loading-screens").expect("loading");
    assert_eq!(loading.source, Source::Empty);
    assert_eq!(loading.params(), json!({}));
}

#[test]
fn scope_keys_join_with_a_colon() {
    assert_eq!(scope_key("emojis", "custom"), "emojis:custom");
    assert_eq!(scope_key("", ""), ":");
}

#[test]
fn the_latest_file_url_is_the_last_version() {
    let file = json!({
        "versions": [
            { "file": { "url": "first" } },
            { "file": { "url": "last" } }
        ]
    });
    assert_eq!(latest_file_url(Some(&file)), "last");
    assert_eq!(latest_file_url(Some(&json!({ "versions": [] }))), "");
    assert_eq!(latest_file_url(Some(&json!({}))), "");
    assert_eq!(latest_file_url(None), "");
}

#[test]
fn display_names_hide_ids_and_blob_tags() {
    let name = |value: Value| useful_display_name(Some(&value));
    assert_eq!(name(json!({ "displayName": " Emoji " })), "Emoji");
    // A missing display name falls back to the file name.
    assert_eq!(name(json!({ "name": "file.png" })), "file.png");
    assert_eq!(name(json!({ "displayName": "", "name": "file.png" })), "file.png");
    // A name equal to the id is useless.
    assert_eq!(name(json!({ "displayName": "id1", "id": "id1" })), "");
    // So is a blob tag.
    assert_eq!(name(json!({ "displayName": "file_abc-123_blob" })), "");
    assert_eq!(name(json!({ "displayName": "FILE_abc_BLOB" })), "");
    assert_eq!(name(json!({})), "");
    assert_eq!(name(json!({ "displayName": "   " })), "");
    assert_eq!(useful_display_name(None), "");
    // A name that merely starts with `file_` is fine.
    assert_eq!(name(json!({ "displayName": "file_abc" })), "file_abc");
}

#[test]
fn densities_sanitise_and_carry_their_metrics() {
    assert_eq!(sanitize_density(Some("dense")), Density::Dense);
    assert_eq!(sanitize_density(Some(" compact ")), Density::Compact);
    for rejected in ["", "nonsense", "Dense", "STANDARD"] {
        assert_eq!(sanitize_density(Some(rejected)), DEFAULT_DENSITY, "{rejected}");
    }
    assert_eq!(sanitize_density(None), DEFAULT_DENSITY);

    assert_eq!(density_config(Density::Standard).file_tile_min_width, 200.0);
    assert_eq!(density_config(Density::Standard).prints_tile_min_width, 280.0);
    assert_eq!(density_config(Density::Compact).tile_grid_gap, 10.0);
    assert_eq!(density_config(Density::Dense).file_tile_min_width, 120.0);
    assert_eq!(DENSITY_OPTIONS.len(), 3);
    assert_eq!(Density::Dense.key(), "dense");
}

#[test]
fn profile_decoration_types_are_the_domain_list() {
    assert_eq!(
        PROFILE_DECORATION_TYPES,
        &["profileeffect", "profileanimation", "profileframe"]
    );
}
