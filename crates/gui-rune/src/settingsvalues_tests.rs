//! Tests moved out of `settingsvalues.rs` so both files stay inside the
//! 400-line cap.

use super::*;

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
