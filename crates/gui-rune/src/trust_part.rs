use super::*;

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
    match profile.and_then(Value::as_object) {
        Some(map) => profile_language_rows_map(map),
        None => Vec::new(),
    }
}

/// Same as [`profile_language_rows`], borrowing an object map directly.
#[must_use]
pub fn profile_language_rows_map(profile: &serde_json::Map<String, Value>) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    let mut push_key = |raw_key: &str, value: String, rows: &mut Vec<(String, String)>| {
        let lowered = raw_key.trim().to_lowercase();
        let key = lowered.strip_prefix("language_").unwrap_or(&lowered);
        if key.is_empty() || seen.contains(key) {
            return;
        }
        let key = key.to_owned();
        let value = if value.is_empty() {
            language_display_name(&key)
        } else {
            value
        };
        rows.push((key.clone(), value));
        seen.insert(key);
    };

    let mut add = |entry: &Value, rows: &mut Vec<(String, String)>| {
        if let Some(text) = entry.as_str() {
            push_key(text, String::new(), rows);
        } else if entry.is_object() {
            let option = LanguageOption::from_json(entry);
            let raw = [&option.key, &option.id, &option.value, &option.label, &option.name]
                .into_iter()
                .flatten()
                .find(|text| !text.is_empty())
                .map(String::as_str)
                .unwrap_or_default();
            push_key(raw, option.first_text().unwrap_or("").trim().to_owned(), rows);
        } else {
            let text = normalize_language_key(Some(entry));
            push_key(&text, String::new(), rows);
        }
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
            if let Some(raw) = tag.as_str() {
                let normalized = raw.trim().to_lowercase();
                if let Some(lang) = normalized.strip_prefix("language_") {
                    push_key(lang, String::new(), &mut rows);
                }
            }
        }
    }
    rows
}

#[cfg(test)]
#[path = "trust_tests.rs"]
mod tests;
