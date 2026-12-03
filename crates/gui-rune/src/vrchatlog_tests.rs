//! Tests moved out of `vrchatlog.rs` so both files stay inside the
//! 400-line cap.

use super::*;



fn make_entry(file: &str, line: i64, level: &str, category: Option<&str>) -> Entry {
    Entry {
        file_name: file.to_owned(),
        line_number: line,
        timestamp: "12:00:00".into(),
        level: level.to_owned(),
        category: category.map(str::to_owned),
        message: format!("message {line}"),
        raw: None,
        continuation_lines: Vec::new(),
    }
}

#[test]
fn the_constants_are_the_web_values() {
    assert_eq!(LEVELS, &["Debug", "Warning", "Error"]);
    assert_eq!(ALL_CATEGORY, "__all__");
    assert_eq!(PAGE_LIMIT, 350);
    assert_eq!(TAIL_LIMIT, 300);
    assert_eq!(MAX_CLIENT_ENTRIES, 2500);
    assert_eq!(FOLLOW_INTERVAL_MS, 2000);
    assert_eq!(ROW_HEIGHT, 30.0);
    assert_eq!(HEADER_HEIGHT, 30.0);
    assert_eq!(ROW_OVERSCAN, 18);
    assert_eq!(LOAD_OLDER_HEIGHT, 40.0);
    assert_eq!(TABLE_GRID_CLASS, "grid-cols-[64px_172px_78px_minmax(136px,190px)_minmax(420px,1fr)]");
    assert!(is_level("Debug"));
    assert!(!is_level("debug"));
}

#[test]
fn prefs_default_to_every_level_and_follow_latest() {
    let prefs = Prefs::normalize(None);
    assert_eq!(prefs.levels, vec!["Debug", "Warning", "Error"]);
    assert!(prefs.categories.is_empty());
    assert_eq!(prefs.search_query, "");
    assert!(!prefs.search_case_sensitive);
    assert!(!prefs.search_regex);
    assert!(prefs.follow_latest);
    assert_eq!(prefs.recent_file_name, "");
    assert_eq!(Prefs::default(), prefs);
    // Non-objects are ignored entirely.
    assert_eq!(Prefs::normalize(Some(&json!("nope"))), prefs);
    assert_eq!(Prefs::normalize(Some(&json!([1]))), prefs);
}

#[test]
fn prefs_filter_levels_and_fall_back_when_empty() {
    let prefs = Prefs::normalize(Some(&json!({ "levels": ["Error", "nope", 7] })));
    assert_eq!(prefs.levels, vec!["Error"]);
    let prefs = Prefs::normalize(Some(&json!({ "levels": ["nope"] })));
    assert_eq!(prefs.levels, vec!["Debug", "Warning", "Error"]);
    let prefs = Prefs::normalize(Some(&json!({ "levels": [] })));
    assert_eq!(prefs.levels, vec!["Debug", "Warning", "Error"]);
}

#[test]
fn prefs_migrate_the_legacy_category_field() {
    // `categories` wins when present.
    let prefs = Prefs::normalize(Some(&json!({
        "categories": ["a", "", "b"],
        "category": "legacy"
    })));
    assert_eq!(prefs.categories, vec!["a", "b"]);
    // Otherwise the legacy single value is promoted...
    let prefs = Prefs::normalize(Some(&json!({ "category": "legacy" })));
    assert_eq!(prefs.categories, vec!["legacy"]);
    // ...unless it is the `__all__` sentinel.
    let prefs = Prefs::normalize(Some(&json!({ "category": ALL_CATEGORY })));
    assert!(prefs.categories.is_empty());
    let prefs = Prefs::normalize(Some(&json!({ "category": "" })));
    assert!(prefs.categories.is_empty());
    // An empty `categories` array does not fall through to the legacy field.
    let prefs = Prefs::normalize(Some(&json!({ "categories": [], "category": "legacy" })));
    assert!(prefs.categories.is_empty());
}

#[test]
fn prefs_flags_and_text_use_the_js_defaults() {
    let prefs = Prefs::normalize(Some(&json!({
        "followLatest": false,
        "searchCaseSensitive": true,
        "searchQuery": "",
        "recentFileName": "x.log"
    })));
    assert!(!prefs.follow_latest);
    assert!(prefs.search_case_sensitive);
    // An empty query is not a value.
    assert_eq!(prefs.search_query, "");
    assert_eq!(prefs.recent_file_name, "x.log");
    // Wrong types are ignored.
    let prefs = Prefs::normalize(Some(&json!({ "followLatest": "yes", "searchQuery": 42 })));
    assert!(prefs.follow_latest);
    assert_eq!(prefs.search_query, "");
}

#[test]
fn prefs_round_trip_through_their_json() {
    let prefs = Prefs {
        levels: vec!["Error".into()],
        categories: vec!["Network".into()],
        search_query: "x".into(),
        search_case_sensitive: true,
        search_regex: true,
        follow_latest: false,
        recent_file_name: "a.log".into(),
    };
    assert_eq!(Prefs::normalize(Some(&prefs.to_json())), prefs);
}

#[test]
fn file_labels_mark_the_latest_file() {
    assert_eq!(file_label("a.log", 0.0, false, "Latest"), "a.log (0 B)");
    assert_eq!(
        file_label("a.log", 2048.0, true, "Latest"),
        "a.log (2.0 KB, Latest)"
    );
}

#[test]
fn level_classes_and_chips() {
    assert!(level_class("Error").contains("red"));
    assert!(level_class("Warning").contains("amber"));
    assert!(level_class("Debug").contains("sky"));
    // An unknown level draws the debug colours.
    assert_eq!(level_class("nonsense"), level_class("Debug"));
    assert_eq!(level_chip_class("Error", false), "text-muted-foreground");
    assert_eq!(level_chip_class("Error", true), level_class("Error"));
}

#[test]
fn a_literal_matcher_highlights_case_insensitively() {
    let matcher = Matcher::build("ERR", false, false).expect("matcher");
    let segments = matcher.split("an error here");
    assert_eq!(segments.len(), 3);
    assert!(!segments[0].matched);
    assert_eq!(segments[1].text, "err");
    assert!(segments[1].matched);
    assert_eq!(segments[2].text, "or here");

    let sensitive = Matcher::build("ERR", true, false).expect("matcher");
    assert_eq!(
        sensitive.split("an error here"),
        vec![Segment {
            text: "an error here".to_owned(),
            matched: false
        }]
    );
}

#[test]
fn a_literal_matcher_handles_repeats_and_edges() {
    let matcher = Matcher::build("ab", false, false).expect("matcher");
    assert_eq!(
        matcher.split("abab"),
        vec![
            Segment { text: "ab".into(), matched: true },
            Segment { text: "ab".into(), matched: true },
        ]
    );
    assert_eq!(
        matcher.split("ab"),
        vec![Segment { text: "ab".into(), matched: true }]
    );
    assert_eq!(
        matcher.split("xab"),
        vec![
            Segment { text: "x".into(), matched: false },
            Segment { text: "ab".into(), matched: true },
        ]
    );
}

#[test]
fn empty_queries_and_bad_regexes_have_no_matcher() {
    assert!(Matcher::build("", false, false).is_none());
    assert!(Matcher::build("   ", false, false).is_none());
    assert!(Matcher::build("   ", false, true).is_none());
    // An invalid regex does not compile.
    assert!(Matcher::build("(unclosed", false, true).is_none());
    // An unmatcher text splits into one unmatched run.
    let matcher = Matcher::build("x", false, false).expect("matcher");
    assert_eq!(
        matcher.split(""),
        vec![Segment { text: String::new(), matched: false }]
    );
    assert_eq!(
        matcher.split("abc"),
        vec![Segment { text: "abc".into(), matched: false }]
    );
}

#[test]
fn a_regex_matcher_splits_every_match() {
    let matcher = Matcher::build(r"\d+", false, true).expect("matcher");
    assert_eq!(
        matcher.split("a1b22c"),
        vec![
            Segment { text: "a".into(), matched: false },
            Segment { text: "1".into(), matched: true },
            Segment { text: "b".into(), matched: false },
            Segment { text: "22".into(), matched: true },
            Segment { text: "c".into(), matched: false },
        ]
    );
    // Case-insensitive by default.
    let matcher = Matcher::build("abc", false, true).expect("matcher");
    assert_eq!(
        matcher.split("ABC"),
        vec![Segment { text: "ABC".into(), matched: true }]
    );
    let sensitive = Matcher::build("abc", true, true).expect("matcher");
    assert_eq!(
        sensitive.split("ABC"),
        vec![Segment { text: "ABC".into(), matched: false }]
    );
}

#[test]
fn merging_keeps_the_last_entry_for_a_key_and_sorts_by_line() {
    let current = vec![make_entry("a.log", 3, "Debug", None), make_entry("a.log", 1, "Debug", None)];
    let mut update = make_entry("a.log", 3, "Error", Some("Network"));
    update.message = "updated".into();
    let incoming = vec![update, make_entry("a.log", 2, "Warning", Some("Network"))];
    let merged = merge_entries(&current, &incoming, false);
    assert_eq!(merged.len(), 3);
    assert_eq!(merged[0].line_number, 1);
    assert_eq!(merged[1].line_number, 2);
    assert_eq!(merged[2].line_number, 3);
    // The incoming entry replaced the current one of the same key.
    assert_eq!(merged[2].level, "Error");
    assert_eq!(merged[2].message, "updated");
    assert_eq!(entry_key(&merged[2]), "a.log:3");
}

#[test]
fn merging_trims_to_the_newest_entries_when_asked() {
    let current: Vec<Entry> = (0..MAX_CLIENT_ENTRIES as i64)
        .map(|line| make_entry("a.log", line, "Debug", None))
        .collect();
    let incoming = vec![make_entry("a.log", MAX_CLIENT_ENTRIES as i64, "Debug", None)];
    let merged = merge_entries(&current, &incoming, true);
    assert_eq!(merged.len(), MAX_CLIENT_ENTRIES);
    // The oldest entry was dropped, the newest kept.
    assert_eq!(merged[0].line_number, 1);
    assert_eq!(
        merged[MAX_CLIENT_ENTRIES - 1].line_number,
        MAX_CLIENT_ENTRIES as i64
    );
    // Without trimming the list grows.
    assert_eq!(
        merge_entries(&current, &incoming, false).len(),
        MAX_CLIENT_ENTRIES + 1
    );
    // An empty merge is empty.
    assert!(merge_entries(&[], &[], true).is_empty());
}

#[test]
fn categories_merge_into_a_sorted_union() {
    let current = vec!["Network".to_owned(), "Audio".to_owned()];
    let incoming = vec![
        make_entry("a", 1, "Debug", Some("Network")),
        make_entry("a", 2, "Debug", Some("Rendering")),
        make_entry("a", 3, "Debug", None),
        make_entry("a", 4, "Debug", Some("")),
    ];
    assert_eq!(
        merge_categories(&current, &incoming),
        vec!["Audio".to_owned(), "Network".to_owned(), "Rendering".to_owned()]
    );
    assert!(merge_categories(&[], &[]).is_empty());
}

#[test]
fn entry_text_prefers_the_raw_line() {
    let mut entry = make_entry("a.log", 1, "Error", None);
    entry.continuation_lines = vec!["  at Foo".into(), "  at Bar".into()];
    assert_eq!(
        entry_text(&entry),
        "12:00:00 Error - message 1\n  at Foo\n  at Bar"
    );
    assert_eq!(entry_message_text(&entry), "message 1\n  at Foo\n  at Bar");

    entry.raw = Some("RAW LINE".into());
    assert_eq!(
        entry_text(&entry),
        "RAW LINE\n  at Foo\n  at Bar"
    );
    // An empty raw string is not used.
    entry.raw = Some(String::new());
    assert!(entry_text(&entry).starts_with("12:00:00"));
    // No continuations means a single line.
    let plain = make_entry("a.log", 1, "Debug", None);
    assert_eq!(entry_message_text(&plain), "message 1");
}
