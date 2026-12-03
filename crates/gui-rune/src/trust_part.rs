use super::*;

/// `translatedLanguageNameKeys`: languages named from the translation files.
pub static TRANSLATED_LANGUAGE_KEYS: &[&str] = &[
    "ase", "asf", "bfi", "cmn", "dse", "fsl", "gsg", "jsl", "kvk", "nzs", "tws",
];

/// `PROFILE_LIST_LIMIT`.
pub const PROFILE_LIST_LIMIT: usize = 4;

/// `normalizeLanguageKey`: trimmed, lowercased, `language_` stripped.
#[must_use]
pub fn normalize_language_key(value: Option<&Value>) -> String {
    let text = match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    let lowered = text.trim().to_lowercase();
    lowered
        .strip_prefix("language_")
        .unwrap_or(&lowered)
        .to_owned()
}

/// `fallbackLanguageDisplayName`.
#[must_use]
pub fn language_display_name(key: &str) -> String {
    LANGUAGE_NAMES
        .iter()
        .find(|(name, _)| *name == key)
        .map_or_else(|| key.to_uppercase(), |(_, label)| (*label).to_owned())
}

/// `nativeLanguageName`.
#[must_use]
pub fn native_language_name(value: Option<&Value>) -> String {
    let key = normalize_language_key(value);
    if key.is_empty() {
        return String::new();
    }
    language_display_name(&key)
}

/// `languageShortCode`: two-letter codes when they exist, else the key.
#[must_use]
pub fn language_short_code(value: Option<&Value>) -> String {
    let key = normalize_language_key(value);
    if key.is_empty() || TRANSLATED_LANGUAGE_KEYS.contains(&key.as_str()) {
        return key.to_uppercase();
    }
    // `Intl.getCanonicalLocales(key)[0]` returns the tag itself for a bare
    // language subtag, so both branches of the web check produce the same
    // string; the upper-cased key is the result either way.
    key.to_uppercase()
}

/// `normalizeProfileLanguageKeys`: deduplicated, capped at the profile limit.
#[must_use]
pub fn normalize_profile_language_keys(values: Option<&Value>) -> Vec<String> {
    let Some(values) = values.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut keys: Vec<String> = Vec::new();
    for value in values {
        let key = normalize_language_key(Some(value));
        if key.is_empty() || keys.contains(&key) {
            continue;
        }
        keys.push(key);
        if keys.len() >= PROFILE_LIST_LIMIT {
            break;
        }
    }
    keys
}

/// A language option, as the picker carries it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LanguageOption {
    pub key: Option<String>,
    pub id: Option<String>,
    pub value: Option<String>,
    pub label: Option<String>,
    pub name: Option<String>,
}

impl LanguageOption {
    fn from_json(value: &Value) -> Self {
        let field = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        Self {
            key: field("key"),
            id: field("id"),
            value: field("value"),
            label: field("label"),
            name: field("name"),
        }
    }

    fn first_text(&self) -> Option<&str> {
        [&self.value, &self.label, &self.name]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .find(|text| !text.is_empty())
    }
}

/// `languageOptionLabel`: `Name (KEY)`.
#[must_use]
pub fn language_option_label(option: &LanguageOption) -> String {
    let key = normalize_language_key(
        option
            .key
            .as_deref()
            .filter(|key| !key.is_empty())
            .or(option.value.as_deref())
            .map(|text| Value::String(text.to_owned()))
            .as_ref(),
    );
    let display = option
        .first_text()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| language_display_name(&key));
    if key.is_empty() {
        return display;
    }
    format!("{} ({})", if display.is_empty() { key.to_uppercase() } else { display }, key.to_uppercase())
}

/// `fallbackLanguageOptions`: the shipped names, sorted by key.
#[must_use]
pub fn fallback_language_options() -> Vec<(String, String)> {
    let mut options: Vec<(String, String)> = LANGUAGE_NAMES
        .iter()
        .map(|(key, _)| ((*key).to_owned(), language_display_name(key)))
        .collect();
    options.sort_by_key(|(key, _)| key.clone());
    options
}

/// `normalizeLanguageOptionsFromConfig`: the `SPOKEN_LANGUAGE_OPTIONS` map.
#[must_use]
pub fn language_options_from_config(json: Option<&Value>) -> Vec<(String, String)> {
    let Some(options) = json
        .and_then(|json| json.get("constants"))
        .and_then(|constants| constants.get("LANGUAGE"))
        .and_then(|language| language.get("SPOKEN_LANGUAGE_OPTIONS"))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    let mut rows: Vec<(String, String)> = options
        .iter()
        .map(|(key, value)| {
            (
                normalize_language_key(Some(&Value::String(key.clone()))),
                value.as_str().unwrap_or("").trim().to_owned(),
            )
        })
        .filter(|(key, value)| !key.is_empty() && !value.is_empty())
        .collect();
    // `localeCompare` on the web; a case-insensitive compare is the port.
    rows.sort_by_key(|(_, value)| value.to_lowercase());
    rows
}

/// `normalizeProfileLanguageRows`: `$languages`, `languages`, then the
/// `language_*` tags.
#[must_use]
pub fn profile_language_rows(profile: Option<&Value>) -> Vec<(String, String)> {
    let Some(profile) = profile.filter(|value| value.is_object()) else {
        return Vec::new();
    };
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    let mut add = |entry: &Value, rows: &mut Vec<(String, String)>| {
        let (key, value) = if let Some(text) = entry.as_str() {
            (
                normalize_language_key(Some(&Value::String(text.to_owned()))),
                String::new(),
            )
        } else if entry.is_object() {
            let option = LanguageOption::from_json(entry);
            let raw = [&option.key, &option.id, &option.value, &option.label, &option.name]
                .into_iter()
                .flatten()
                .find(|text| !text.is_empty())
                .cloned()
                .unwrap_or_default();
            (
                normalize_language_key(Some(&Value::String(raw))),
                option.first_text().unwrap_or("").trim().to_owned(),
            )
        } else {
            (normalize_language_key(Some(entry)), String::new())
        };
        if key.is_empty() || seen.contains(&key) {
            return;
        }
        let value = if value.is_empty() {
            language_display_name(&key)
        } else {
            value
        };
        rows.push((key.clone(), value));
        seen.insert(key);
    };

    for field in ["$languages", "languages"] {
        if let Some(entries) = profile.get(field).and_then(Value::as_array) {
            for entry in entries {
                add(entry, &mut rows);
            }
        }
    }
    if let Some(tags) = profile.get("tags").and_then(Value::as_array) {
        for tag in tags {
            let normalized = tag.as_str().unwrap_or("").trim().to_lowercase();
            if normalized.starts_with("language_") {
                add(&Value::String(normalized), &mut rows);
            }
        }
    }
    rows
}

#[cfg(test)]
#[path = "trust_tests.rs"]
mod tests;
