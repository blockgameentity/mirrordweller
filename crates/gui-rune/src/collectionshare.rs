//! Collection share codes, ported 1:1 from
//! `src/shared/constants/collectionShare.ts`.

use std::sync::OnceLock;

use regex::Regex;

/// `COLLECTION_SHORTCODE_RE`: six to twelve ASCII letters or digits.
fn shortcode_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new("^[A-Za-z0-9]{6,12}$").expect("a fixed pattern"))
}

/// `isCollectionShortcode`: whether a trimmed value is a share code.
#[must_use]
pub fn is_shortcode(value: Option<&str>) -> bool {
    value.is_some_and(|value| shortcode_regex().is_match(value.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_six_to_twelve_alphanumerics_count_and_they_are_trimmed() {
        assert!(is_shortcode(Some("abcdef")));
        assert!(is_shortcode(Some("ABC123456789")));
        assert!(is_shortcode(Some("  abcdef  ")));
        assert!(!is_shortcode(None));
        assert!(!is_shortcode(Some("")));
        assert!(!is_shortcode(Some("abcde")));
        assert!(!is_shortcode(Some("abcdefghijklm")));
        assert!(!is_shortcode(Some("abc-def")));
        assert!(!is_shortcode(Some("abc def")));
        assert!(!is_shortcode(Some("abcdeé")));
    }
}

