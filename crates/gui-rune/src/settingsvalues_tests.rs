//! Tests moved out of `settingsvalues.rs` so both files stay inside the
//! 400-line cap.

use super::*;



#[test]
fn page_sizes_are_sanitised_and_sorted() {
    assert_eq!(normalize_table_page_sizes(Some(&[50, 10, 50, 0, -5, 1001, 100])), vec![10, 50, 100]);
    assert_eq!(normalize_table_page_sizes(Some(&[1000])), vec![1000]);
    assert_eq!(normalize_table_page_sizes(Some(&[1])), vec![1]);
    // Everything rejected falls back to the defaults.
    assert_eq!(
        normalize_table_page_sizes(Some(&[0, -1, 1001])),
        TABLE_PAGE_SIZE_DEFAULTS.to_vec()
    );
    // Non-array input uses the defaults.
    assert_eq!(normalize_table_page_sizes(None), TABLE_PAGE_SIZE_DEFAULTS.to_vec());
    assert_eq!(normalize_table_page_sizes(Some(&[])), TABLE_PAGE_SIZE_DEFAULTS.to_vec());
}

#[test]
fn page_size_options_merge_suggestions_and_drafts() {
    let options = build_table_page_size_options(&[3, 7, 20]);
    assert!(options.contains(&3));
    assert!(options.contains(&7));
    assert!(options.contains(&1000));
    // 20 is offered twice but appears once.
    assert_eq!(options.iter().filter(|v| **v == 20).count(), 1);
    // Sorted ascending.
    let mut sorted = options.clone();
    sorted.sort_unstable();
    assert_eq!(options, sorted);
}

#[test]
fn page_size_filtering_matches_substrings() {
    let options = vec![5, 10, 50, 100, 500];
    assert_eq!(filter_table_page_size_options(&options, ""), options);
    assert_eq!(filter_table_page_size_options(&options, "   "), options);
    assert_eq!(filter_table_page_size_options(&options, "10"), vec![10, 100]);
    assert_eq!(filter_table_page_size_options(&options, "0"), vec![10, 50, 100, 500]);
    assert_eq!(filter_table_page_size_options(&options, "9"), Vec::<u32>::new());
    assert!(filter_table_page_size_options(&[], "1").is_empty());
}

#[test]
fn integer_input_takes_the_leading_number() {
    assert_eq!(parse_integer_input("42", 7), 42);
    assert_eq!(parse_integer_input("42px", 7), 42);
    assert_eq!(parse_integer_input("  42", 7), 42);
    assert_eq!(parse_integer_input("-3", 7), -3);
    assert_eq!(parse_integer_input("", 7), 7);
    assert_eq!(parse_integer_input("abc", 7), 7);
    assert_eq!(parse_integer_input("-", 7), 7);
    assert_eq!(parse_integer_input("--", 7), 7);
}

#[test]
fn font_family_lists_accept_identifiers_and_quoted_names() {
    assert!(is_valid_font_family_list("Inter"));
    assert!(is_valid_font_family_list("sans-serif"));
    assert!(is_valid_font_family_list("ui-monospace"));
    assert!(is_valid_font_family_list("_private"));
    assert!(is_valid_font_family_list("Inter, system-ui"));
    assert!(is_valid_font_family_list("'Segoe UI'"));
    assert!(is_valid_font_family_list("\"Segoe UI\""));
    assert!(is_valid_font_family_list("'It\\'s'"));
    // Empty entries and bad leading characters are rejected.
    assert!(!is_valid_font_family_list(""));
    assert!(!is_valid_font_family_list("   "));
    assert!(!is_valid_font_family_list("Inter,"));
    assert!(!is_valid_font_family_list("1Inter"));
    assert!(!is_valid_font_family_list("'unclosed"));
    assert!(!is_valid_font_family_list("'a'b'"));
    // An escape at the very end is not a complete pair.
    assert!(!is_valid_font_family_list("'abc\\"));
    // Over the length cap.
    assert!(!is_valid_font_family_list(&"a".repeat(MAX_CUSTOM_FONT_FAMILY_LENGTH + 1)));
    assert!(is_valid_font_family_list(&"a".repeat(MAX_CUSTOM_FONT_FAMILY_LENGTH)));
}

#[test]
fn quoting_leaves_quoted_and_generic_names_alone() {
    assert_eq!(quote_css_font_family_name("Inter"), "'Inter'");
    assert_eq!(quote_css_font_family_name("Segoe UI"), "'Segoe UI'");
    assert_eq!(quote_css_font_family_name("sans-serif"), "sans-serif");
    assert_eq!(quote_css_font_family_name("SYSTEM-UI"), "SYSTEM-UI");
    assert_eq!(quote_css_font_family_name("'Already'"), "'Already'");
    assert_eq!(quote_css_font_family_name("\"Already\""), "\"Already\"");
    assert_eq!(quote_css_font_family_name(""), "");
    assert_eq!(quote_css_font_family_name("   "), "");
    // Backslashes and quotes are escaped.
    assert_eq!(quote_css_font_family_name("a\\b"), "'a\\\\b'");
    assert_eq!(quote_css_font_family_name("it's"), "'it\\'s'");
}

#[test]
fn composing_a_family_prefers_the_override() {
    let draft = CustomFontDraft {
        primary: "Inter".into(),
        secondary: "Segoe UI".into(),
        override_family: "  ".into(),
    };
    assert_eq!(compose_custom_font_family(&draft), "'Inter', 'Segoe UI', system-ui");

    let override_draft = CustomFontDraft {
        primary: "Inter".into(),
        secondary: String::new(),
        override_family: "'Custom', monospace".into(),
    };
    assert_eq!(compose_custom_font_family(&override_draft), "'Custom', monospace");

    // A secondary equal to the primary is dropped (case-insensitively).
    let duplicate = CustomFontDraft {
        primary: "Inter".into(),
        secondary: "INTER".into(),
        override_family: String::new(),
    };
    assert_eq!(compose_custom_font_family(&duplicate), "'Inter', system-ui");

    // Nothing set yields nothing.
    assert_eq!(compose_custom_font_family(&CustomFontDraft::default()), "");
    let only_secondary = CustomFontDraft {
        secondary: "Inter".into(),
        ..CustomFontDraft::default()
    };
    assert_eq!(compose_custom_font_family(&only_secondary), "'Inter', system-ui");
    // A generic primary is not quoted twice.
    let generic = CustomFontDraft {
        primary: "monospace".into(),
        ..CustomFontDraft::default()
    };
    assert_eq!(compose_custom_font_family(&generic), "monospace, system-ui");
}

#[test]
fn the_effective_draft_depends_on_the_mode() {
    let draft = CustomFontDraft {
        primary: " Inter ".into(),
        secondary: " Segoe ".into(),
        override_family: " 'X' ".into(),
    };
    let installed = create_effective_custom_font_draft(&draft, CustomFontMode::Installed);
    assert_eq!(installed.primary, "Inter");
    assert_eq!(installed.secondary, "Segoe");
    assert_eq!(installed.override_family, "");
    let css = create_effective_custom_font_draft(&draft, CustomFontMode::Css);
    assert_eq!(css.primary, "");
    assert_eq!(css.secondary, "");
    assert_eq!(css.override_family, "'X'");
}

#[test]
fn the_legacy_font_family_becomes_the_override() {
    let legacy = FontPrefs {
        custom_font_family: " 'Legacy', sans-serif ".into(),
        app_font_family: "custom".into(),
        ..FontPrefs::default()
    };
    let draft = create_custom_font_draft_from_prefs(&legacy);
    assert_eq!(draft.override_family, "'Legacy', sans-serif");
    assert_eq!(draft.primary, "");

    // Not active: the legacy value is ignored.
    let inactive = FontPrefs {
        custom_font_family: "'Legacy'".into(),
        app_font_family: "default".into(),
        ..FontPrefs::default()
    };
    assert_eq!(create_custom_font_draft_from_prefs(&inactive), CustomFontDraft::default());

    // Split fields win over the legacy value.
    let split = FontPrefs {
        custom_font_primary: " Inter ".into(),
        custom_font_family: "'Legacy'".into(),
        app_font_family: "custom".into(),
        ..FontPrefs::default()
    };
    let draft = create_custom_font_draft_from_prefs(&split);
    assert_eq!(draft.primary, "Inter");
    assert_eq!(draft.override_family, "");
}
