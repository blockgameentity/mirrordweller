//! Provider presets and the rules of an endpoint being edited.

pub(super) const CUSTOM: &str = "custom";

/// `(id, saved name, shown name, base URL)`.
pub(super) const PRESETS: [(&str, &str, &str, &str); 6] = [
    ("openai", "OpenAI", "OpenAI", "https://api.openai.com/v1"),
    ("openrouter", "OpenRouter", "OpenRouter", "https://openrouter.ai/api/v1"),
    (
        "gemini",
        "Google Gemini",
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
    ),
    ("deepseek", "DeepSeek", "DeepSeek", "https://api.deepseek.com"),
    ("xai", "xAI", "xAI (Grok)", "https://api.x.ai/v1"),
    ("siliconflow", "SiliconFlow", "SiliconFlow", "https://api.siliconflow.cn/v1"),
];

/// A base URL without trailing slashes or the request path.
pub(super) fn base(url: &str) -> String {
    let mut value = url.trim().trim_end_matches('/').to_owned();
    if value.to_ascii_lowercase().ends_with("/chat/completions") {
        value.truncate(value.len() - "/chat/completions".len());
    }
    value.trim_end_matches('/').to_owned()
}

/// The preset a name and URL belong to, or `custom`.
pub(super) fn preset_of(url: &str, name: &str) -> &'static str {
    let url = base(url);
    PRESETS
        .iter()
        .find(|(_, preset, _, preset_url)| *preset == name.trim() && base(preset_url) == url)
        .map_or(CUSTOM, |(id, ..)| id)
}

pub(super) fn valid_url(value: &str) -> bool {
    let value = value.trim().to_ascii_lowercase();
    let rest = value.strip_prefix("https://").or_else(|| value.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        !rest.starts_with(['/', ':', '?', '#'])
            && !rest.is_empty()
            && !rest.contains(char::is_whitespace)
    })
}

/// Sorted, without blanks or repeats.
pub(super) fn merge(lists: &[&[String]]) -> Vec<String> {
    let mut models: Vec<String> = lists
        .iter()
        .flat_map(|list| list.iter())
        .map(|model| model.trim().to_owned())
        .filter(|model| !model.is_empty())
        .collect();
    models.sort();
    models.dedup();
    models
}

/// Model ids typed by hand, split on commas and newlines.
pub(super) fn parse_ids(text: &str) -> Vec<String> {
    let ids: Vec<String> = text.split([',', '\n']).map(str::to_owned).collect();
    merge(&[&ids])
}

/// What an upsert should do with the key: `None` keeps the saved one.
pub(super) fn key_input(saved: bool, clear: bool, typed: &str) -> Option<String> {
    let typed = typed.trim();
    if !saved {
        return Some(typed.to_owned());
    }
    if clear {
        return Some(String::new());
    }
    (!typed.is_empty()).then(|| typed.to_owned())
}

pub(super) fn summary(models: &[String]) -> String {
    if models.len() <= 3 {
        return models.join(", ");
    }
    format!("{} +{}", models[..3].join(", "), models.len() - 3)
}
