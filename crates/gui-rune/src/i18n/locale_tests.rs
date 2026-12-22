use super::locale::{category, lookup_in};
use super::*;

#[test]
fn every_language_has_a_dictionary() {
    for (index, (code, _)) in LANGUAGES.iter().enumerate() {
        assert!(lookup_in(index, "nav_tooltip.charts").is_some(), "{code} has no strings");
    }
}

#[test]
fn a_missing_translation_falls_back_to_english() {
    assert_eq!(t("no.such.key", "Fallback"), "Fallback");
}

#[test]
fn plural_categories_follow_the_language() {
    for (language, count, expected) in [
        ("en", 1, "one"),
        ("en", 0, "other"),
        ("ru", 21, "one"),
        ("ru", 11, "many"),
        ("ru", 3, "few"),
        ("ru", 13, "many"),
        ("cs", 4, "few"),
        ("cs", 5, "other"),
        ("ja", 1, "other"),
        ("fr", 0, "one"),
    ] {
        assert_eq!(category(language, count), expected, "{language} {count}");
    }
}
