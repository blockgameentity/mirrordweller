//! Tests moved out of `inventory.rs` so both files stay inside the
//! 400-line cap.

use super::*;



#[test]
fn every_category_has_its_tabs_in_order() {
    let keys: Vec<&str> = CATEGORIES.iter().map(|c| c.key).collect();
    assert_eq!(keys, CATEGORY_ORDER);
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
    assert_eq!(Source::File.key(), "file");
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
fn emoji_styles_resolve_case_insensitively() {
    assert_eq!(resolve_emoji_style("loop"), "Loop");
    assert_eq!(resolve_emoji_style("PINGPONG"), "PingPong");
    assert_eq!(resolve_emoji_style(" reverse "), "Reverse");
    assert_eq!(resolve_emoji_style("nonsense"), "Stop");
    assert_eq!(resolve_emoji_style(""), "Stop");
    assert_eq!(emoji_style_value("Loop"), "loop");
    assert_eq!(emoji_style_value("PingPong"), "pingpong");
    assert_eq!(emoji_style_value("nonsense"), "stop");
}

#[test]
fn upload_params_switch_on_animation() {
    let still = EmojiSettings {
        animation_style: "Loop".into(),
        ..EmojiSettings::default()
    };
    assert_eq!(
        build_emoji_upload_params(&still),
        json!({ "tag": "emoji", "animationStyle": "loop", "maskTag": "square" })
    );

    let animated = EmojiSettings {
        is_animated: true,
        animation_style: "PingPong".into(),
        fps: 30,
        frames: 12,
        loop_ping_pong: true,
    };
    assert_eq!(
        build_emoji_upload_params(&animated),
        json!({
            "tag": "emojianimated",
            "animationStyle": "pingpong",
            "maskTag": "square",
            "frames": 12,
            "framesOverTime": 30,
            "loopStyle": "pingpong"
        })
    );

    // Out-of-range values clamp instead of failing.
    let clamped = EmojiSettings {
        is_animated: true,
        fps: 500,
        frames: 1,
        ..EmojiSettings::default()
    };
    let params = build_emoji_upload_params(&clamped);
    assert_eq!(params["frames"], json!(2));
    assert_eq!(params["framesOverTime"], json!(64));
    assert!(params.get("loopStyle").is_none());
}

#[test]
fn file_names_carry_the_emoji_settings() {
    let parsed = parse_emoji_settings(
        "file_abc_LoopanimationStyle_12frames_30fps_pingpongloopStyle.png",
        None,
    );
    // `replace('animationStyle', '')` leaves "Loop" behind, and the later
    // `12frames` token is what marks the file animated.
    assert_eq!(parsed.animation_style, "Loop");
    assert_eq!(parsed.frames, 12);
    assert_eq!(parsed.fps, 30);
    assert!(parsed.loop_ping_pong);
    assert!(parsed.is_animated);

    // Without a `frames` token the file stays still, and the style wins over
    // an earlier one.
    let style_only = parse_emoji_settings("x_PingPonganimationStyle", None);
    assert_eq!(style_only.animation_style, "PingPong");
    assert!(!style_only.is_animated);

    // A file name with no tokens keeps the defaults.
    assert_eq!(parse_emoji_settings("plain.png", None), EmojiSettings::default());
    // Existing settings are the base.
    let current = EmojiSettings {
        fps: 24,
        is_animated: true,
        ..EmojiSettings::default()
    };
    assert_eq!(parse_emoji_settings("plain", Some(&current)), current);
    // Out-of-range numbers clamp.
    let parsed = parse_emoji_settings("x_100frames_0fps", None);
    assert_eq!(parsed.frames, 64);
    assert_eq!(parsed.fps, 15);
    assert!(parsed.is_animated);
}

#[test]
fn screenshot_day_keys_are_utc_days() {
    assert_eq!(screenshot_day_key(0), "");
    assert_eq!(screenshot_day_key(1_709_622_489_000), "2024-03-05");
    assert_eq!(screenshot_day_key(1_709_596_800_000), "2024-03-05");
    // A negative timestamp is a real date, not an error.
    assert_eq!(screenshot_day_key(-1_000), "1969-12-31");
    // Absurd values are rejected rather than panicking.
    assert_eq!(screenshot_day_key(i64::MAX), "");
}

#[test]
fn timeline_marks_one_per_month() {
    let rows = vec![
        TimelineRow { top: 0.0, section_key: Some("2024-03".into()) },
        TimelineRow { top: 10.0, section_key: Some("2024-03".into()) },
        TimelineRow { top: 20.0, section_key: Some("2024-04".into()) },
        TimelineRow { top: 30.0, section_key: None },
        TimelineRow { top: 40.0, section_key: Some("2023-12".into()) },
    ];
    let marks = timeline_marks(&rows);
    assert_eq!(marks.len(), 3);
    assert_eq!(marks[0].month_key, "2024-03");
    assert_eq!(marks[0].year, "2024");
    assert_eq!(marks[0].top, 0.0);
    assert_eq!(marks[1].month_key, "2024-04");
    assert_eq!(marks[2].year, "2023");
    // March 1 2024 is 19783 days after the epoch.
    assert_eq!(marks[0].month_start_ms, 1_709_251_200_000);
    // A year boundary is a new mark even at the same month number.
    let rows = vec![
        TimelineRow { top: 0.0, section_key: Some("2024-01".into()) },
        TimelineRow { top: 1.0, section_key: Some("2023-01".into()) },
    ];
    assert_eq!(timeline_marks(&rows).len(), 2);
    assert!(timeline_marks(&[]).is_empty());
}

#[test]
fn marks_and_sections_track_the_scroll_offset() {
    let rows = vec![
        TimelineRow { top: 0.0, section_key: Some("2024-03".into()) },
        TimelineRow { top: 50.0, section_key: Some("2024-04".into()) },
        TimelineRow { top: 100.0, section_key: Some("2024-05".into()) },
    ];
    let marks = timeline_marks(&rows);
    assert_eq!(mark_at(&marks, 0.0).expect("mark").month_key, "2024-03");
    // The break is `top > scrollTop + 1`, so a mark one pixel below the
    // offset is still current.
    assert_eq!(mark_at(&marks, 48.0).expect("mark").month_key, "2024-03");
    assert_eq!(mark_at(&marks, 49.0).expect("mark").month_key, "2024-04");
    assert_eq!(mark_at(&marks, 50.0).expect("mark").month_key, "2024-04");
    assert_eq!(mark_at(&marks, 1000.0).expect("mark").month_key, "2024-05");
    assert!(mark_at(&[], 0.0).is_none());

    assert_eq!(current_section(&rows, 0.0).expect("row").top, 0.0);
    assert_eq!(current_section(&rows, 60.0).expect("row").top, 50.0);
    assert!(current_section(&[], 0.0).is_none());
    // Rows without a section are skipped.
    let rows = vec![TimelineRow { top: 0.0, section_key: None }];
    assert!(current_section(&rows, 10.0).is_none());
}

#[test]
fn profile_decoration_types_are_the_domain_list() {
    assert_eq!(
        PROFILE_DECORATION_TYPES,
        &["profileeffect", "profileanimation", "profileframe"]
    );
}
