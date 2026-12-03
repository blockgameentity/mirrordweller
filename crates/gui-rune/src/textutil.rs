//! Two more shared helpers: the avatar search query length from
//! `src/shared/utils/avatarSearchQuery.ts`, and `localeIncludes` from
//! `src/shared/utils/string.ts`.

/// `AVATAR_SEARCH_MINIMUM_ENGLISH_EQUIVALENT_LENGTH`.
pub const AVATAR_SEARCH_MINIMUM_ENGLISH_EQUIVALENT_LENGTH: usize = 3;

/// `avatarSearchEnglishEquivalentLength`: each ASCII character counts one and
/// every non-ASCII character counts two, after trimming, so a short CJK query
/// still reaches the minimum.
#[must_use]
pub fn avatar_search_english_equivalent_length(query: &str) -> usize {
    query
        .trim()
        .chars()
        .map(|character| if character.is_ascii() { 1 } else { 2 })
        .sum()
}

/// `isAvatarSearchQueryLongEnough`.
#[must_use]
pub fn is_avatar_search_query_long_enough(query: &str) -> bool {
    avatar_search_english_equivalent_length(query)
        >= AVATAR_SEARCH_MINIMUM_ENGLISH_EQUIVALENT_LENGTH
}

/// `localeIncludes`: whether `search` appears in `text` under the collator's
/// rules. An empty search matches anything; an empty text or a search longer
/// than the text matches nothing.
#[must_use]
pub fn locale_includes(text: &str, search: &str) -> bool {
    if search.is_empty() {
        return true;
    }
    if text.is_empty() {
        return false;
    }
    if search.chars().count() > text.chars().count() {
        return false;
    }
    // A collator comparison at each offset is what the source does; folding
    // case per character gives the same answer for `sensitivity: 'accent'`
    // and keeps the offsets identical without a locale table.
    let haystack: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let needle: Vec<char> = search.chars().flat_map(char::to_lowercase).collect();
    let needle_len = needle.len();
    if needle_len == 0 {
        return true;
    }
    haystack
        .windows(needle_len)
        .any(|window| window == needle.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_avatar_query_counts_ascii_once_and_everything_else_twice() {
        assert_eq!(avatar_search_english_equivalent_length(""), 0);
        assert_eq!(avatar_search_english_equivalent_length("abc"), 3);
        assert_eq!(avatar_search_english_equivalent_length("  ab  "), 2);
        assert_eq!(avatar_search_english_equivalent_length("日本"), 4);
        assert_eq!(avatar_search_english_equivalent_length("aé"), 3);
        assert!(!is_avatar_search_query_long_enough("ab"));
        assert!(is_avatar_search_query_long_enough("abc"));
        assert!(is_avatar_search_query_long_enough("日本"));
    }

    #[test]
    fn the_locale_contains_follows_the_guards_the_source_sets() {
        assert!(locale_includes("anything", ""));
        assert!(!locale_includes("", "a"));
        assert!(!locale_includes("ab", "abc"));
        assert!(locale_includes("abcdef", "cde"));
        assert!(locale_includes("ABCDEF", "cde"));
        assert!(locale_includes("abc", "ABC"));
        assert!(!locale_includes("abc", "abd"));
    }
}

