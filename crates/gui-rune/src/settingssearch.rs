//! `src/shared/utils/settingsSearch.ts`: how the settings page matches a query
//! against its rows. The scoring weights are the source's, and the
//! comparison is a plain substring test so the ranking is reproducible.

/// `KATAKANA_TO_HIRAGANA_OFFSET`: the code-point distance between the two
/// kana blocks, so a hiragana query finds a katakana label.
pub const KATAKANA_TO_HIRAGANA_OFFSET: u32 = 0x60;

/// `LABEL_WEIGHT`.
pub const LABEL_WEIGHT: u32 = 3;
/// `DESCRIPTION_WEIGHT`.
pub const DESCRIPTION_WEIGHT: u32 = 2;
/// `CONTEXT_WEIGHT`.
pub const CONTEXT_WEIGHT: u32 = 1;

/// `normalizeSettingsSearchText`: lowercased, katakana folded to hiragana,
/// whitespace runs collapsed to one space, trimmed.
#[must_use]
pub fn normalize_search_text(value: &str) -> String {
    let folded: String = value
        .chars()
        .map(|character| {
            let code = character as u32;
            if (0x30A1..=0x30F6).contains(&code) {
                char::from_u32(code - KATAKANA_TO_HIRAGANA_OFFSET).unwrap_or(character)
            } else {
                character
            }
        })
        .collect();
    folded
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// One row of the index: what a query is matched against.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    /// The row's identity, which the caller maps back to a manifest entry.
    pub id: String,
    pub labels: Vec<String>,
    pub descriptions: Vec<String>,
    pub context: Vec<String>,
}

impl Document {
    /// Build a document from raw strings, normalising each one.
    #[must_use]
    pub fn new(id: &str, labels: &[&str], descriptions: &[&str], context: &[&str]) -> Self {
        let normalise = |values: &[&str]| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            for value in values {
                let value = normalize_search_text(value);
                if !value.is_empty() && !out.contains(&value) {
                    out.push(value);
                }
            }
            out
        };
        Self {
            id: id.to_owned(),
            labels: normalise(labels),
            descriptions: normalise(descriptions),
            context: normalise(context),
        }
    }
}

/// `scoreToken`: the best field a token hits, or zero when it hits none.
#[must_use]
pub fn score_token(document: &Document, token: &str) -> u32 {
    if document.labels.iter().any(|text| text.contains(token)) {
        return LABEL_WEIGHT;
    }
    if document
        .descriptions
        .iter()
        .any(|text| text.contains(token))
    {
        return DESCRIPTION_WEIGHT;
    }
    if document.context.iter().any(|text| text.contains(token)) {
        return CONTEXT_WEIGHT;
    }
    0
}

/// `searchSettingsIndex`: the rows every token of the query hits, best first,
/// with ties keeping the index's order. An empty query matches nothing.
#[must_use]
pub fn search_index<'a>(index: &'a [Document], query: &str, limit: usize) -> Vec<&'a Document> {
    let normalized = normalize_search_text(query);
    let tokens: Vec<&str> = normalized.split(' ').filter(|t| !t.is_empty()).collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(u32, usize, &Document)> = Vec::new();
    for (order, document) in index.iter().enumerate() {
        let mut score = 0;
        let mut misses = false;
        for token in &tokens {
            let token_score = score_token(document, token);
            if token_score == 0 {
                misses = true;
                break;
            }
            score += token_score;
        }
        if misses {
            continue;
        }
        // A label that starts with the whole query gets one more label's worth,
        // which is the source's `startsWith` bonus.
        if document.labels.iter().any(|text| text.starts_with(&normalized)) {
            score += LABEL_WEIGHT;
        }
        scored.push((score, order, document));
    }
    scored.sort_by(|left, right| right.0.cmp(&left.0).then(left.1.cmp(&right.1)));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, _, document)| document)
        .collect()
}


#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> Vec<Document> {
        vec![
            Document::new(
                "startup",
                &["Start at Windows Startup"],
                &["Launch Mirrordweller when you sign in"],
                &["System"],
            ),
            Document::new(
                "background",
                &["Background Mode"],
                &["Keep running in the tray"],
                &["System"],
            ),
            Document::new(
                "guide",
                &["ガイド"],
                &["Katakana label"],
                &["System"],
            ),
        ]
    }

    #[test]
    fn normalising_lowercases_collapses_space_and_folds_katakana() {
        assert_eq!(normalize_search_text("  A  B  "), "a b");
        assert_eq!(normalize_search_text("ガイド"), "がいど");
        assert_eq!(normalize_search_text(""), "");
        assert_eq!(normalize_search_text("\u{3000}"), "");
    }

    #[test]
    fn a_label_hit_outranks_a_description_hit_which_outranks_context() {
        let index = index();
        assert_eq!(search_index(&index, "windows", 10)[0].id, "startup");
        assert_eq!(search_index(&index, "tray", 10)[0].id, "background");
        // "system" is only in the context of both rows, so order decides.
        let by_context = search_index(&index, "system", 10);
        assert_eq!(by_context.len(), 3);
        assert_eq!(by_context[0].id, "startup");
    }

    #[test]
    fn every_token_must_hit_and_an_empty_query_matches_nothing() {
        let index = index();
        assert!(search_index(&index, "", 10).is_empty());
        assert!(search_index(&index, "   ", 10).is_empty());
        assert_eq!(search_index(&index, "startup system", 10).len(), 1);
        assert!(search_index(&index, "startup tray", 10).is_empty());
    }

    #[test]
    fn a_kana_query_finds_the_katakana_label() {
        let index = index();
        let found = search_index(&index, "がいど", 10);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "guide");
    }

    #[test]
    fn the_limit_truncates_and_the_prefix_bonus_lifts_the_leading_row() {
        let index = index();
        assert_eq!(search_index(&index, "system", 1).len(), 1);
        assert_eq!(search_index(&index, "system", 0).len(), 0);
        // A row whose label starts with the query beats a later one that only
        // contains it.
        let index = vec![
            Document::new("contains", &["The Background Mode"], &[], &[]),
            Document::new("starts", &["Background Mode"], &[], &[]),
        ];
        assert_eq!(search_index(&index, "background", 10)[0].id, "starts");
    }
}
