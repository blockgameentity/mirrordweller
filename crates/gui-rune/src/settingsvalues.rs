//! Settings value parsing, ported 1:1 from
//! `src/features/settings/settingsValues.ts`.

/// `MAX_CUSTOM_FONT_FAMILY_LENGTH`.
pub const MAX_CUSTOM_FONT_FAMILY_LENGTH: usize = 200;

/// `CSS_GENERIC_FONT_FAMILIES`.
pub static CSS_GENERIC_FONT_FAMILIES: &[&str] = &[
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "emoji",
    "math",
    "fangsong",
];

/// `isValidFontFamilyList`: a comma-separated list of CSS font family tokens.
#[must_use]
pub fn is_valid_font_family_list(value: &str) -> bool {
    let normalized = value.trim();
    if normalized.is_empty() || normalized.chars().count() > MAX_CUSTOM_FONT_FAMILY_LENGTH {
        return false;
    }
    normalized
        .split(',')
        .all(|entry| is_font_family_token(entry.trim()))
}

/// `FONT_FAMILY_TOKEN_PATTERN`: an identifier, or a quoted string.
fn is_font_family_token(entry: &str) -> bool {
    if entry.is_empty() {
        return false;
    }
    if let Some(inner) = strip_quotes(entry, '\'') {
        return is_quoted_body(inner, '\'');
    }
    if let Some(inner) = strip_quotes(entry, '"') {
        return is_quoted_body(inner, '"');
    }
    let mut chars = entry.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first == '-' || first == '_' || first.is_alphabetic()) {
        return false;
    }
    entry
        .chars()
        .all(|c| c == '-' || c == '_' || c.is_alphanumeric() || c.is_whitespace())
}

fn strip_quotes(value: &str, quote: char) -> Option<&str> {
    let rest = value.strip_prefix(quote)?;
    // The last character must be the same quote and must not be escaped.
    let inner = rest.strip_suffix(quote)?;
    Some(inner)
}

/// `\\.|[^'\\]` for the matching quote: every escape consumes a pair.
fn is_quoted_body(inner: &str, quote: char) -> bool {
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == quote {
            return false;
        }
        if c == '\\' {
            // An escape needs a character after it.
            if chars.next().is_none() {
                return false;
            }
        }
    }
    true
}

/// `quoteCssFontFamilyName`.
#[must_use]
pub fn quote_css_font_family_name(value: &str) -> String {
    let name = value.trim();
    if name.is_empty() {
        return String::new();
    }
    let already_quoted = (name.starts_with('\'') && name.ends_with('\'') && name.len() > 1)
        || (name.starts_with('"') && name.ends_with('"') && name.len() > 1);
    if already_quoted || CSS_GENERIC_FONT_FAMILIES.contains(&name.to_lowercase().as_str()) {
        return name.to_owned();
    }
    let escaped = name.replace('\\', "\\\\").replace('\'', "\\'");
    format!("'{escaped}'")
}

/// `CustomFontDraft`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomFontDraft {
    pub primary: String,
    pub secondary: String,
    pub override_family: String,
}

/// `composeCustomFontFamily`.
#[must_use]
pub fn compose_custom_font_family(value: &CustomFontDraft) -> String {
    let override_family = value.override_family.trim();
    if !override_family.is_empty() {
        return override_family.to_owned();
    }
    let primary = value.primary.trim();
    let secondary = value.secondary.trim();
    let mut parts: Vec<String> = Vec::new();
    if !primary.is_empty() {
        parts.push(quote_css_font_family_name(primary));
    }
    if !secondary.is_empty() && secondary.to_lowercase() != primary.to_lowercase() {
        parts.push(quote_css_font_family_name(secondary));
    }
    if parts.is_empty() {
        return String::new();
    }
    parts.push("system-ui".to_owned());
    parts.join(", ")
}

/// The preference fields `createCustomFontDraftFromPrefs` reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontPrefs {
    pub custom_font_primary: String,
    pub custom_font_secondary: String,
    pub custom_font_override: String,
    pub custom_font_family: String,
    pub app_font_family: String,
}

/// `createCustomFontDraftFromPrefs`: a legacy `customFontFamily` becomes the
/// override when custom is active and the split fields are empty.
#[must_use]
pub fn create_custom_font_draft_from_prefs(prefs: &FontPrefs) -> CustomFontDraft {
    let primary = prefs.custom_font_primary.trim().to_owned();
    let secondary = prefs.custom_font_secondary.trim().to_owned();
    let override_family = prefs.custom_font_override.trim().to_owned();
    let is_custom_active = prefs.app_font_family == "custom";
    let legacy_effective = prefs.custom_font_family.trim();

    if is_custom_active
        && primary.is_empty()
        && secondary.is_empty()
        && override_family.is_empty()
        && !legacy_effective.is_empty()
    {
        return CustomFontDraft {
            primary: String::new(),
            secondary: String::new(),
            override_family: legacy_effective.to_owned(),
        };
    }
    CustomFontDraft {
        primary,
        secondary,
        override_family,
    }
}

#[cfg(test)]
#[path = "settingsvalues_tests.rs"]
mod tests;
