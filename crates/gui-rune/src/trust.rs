//! Trust colours and user language handling, ported 1:1 from
//! `src/shared/utils/trustColors.ts`, `src/shared/constants/trustColors.ts`,
//! `src/shared/utils/themeColor.ts` and `src/shared/utils/userLanguage.ts`.

use serde_json::Value;

/// A trust colour entry, with its default colour and presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrustColor {
    pub key: &'static str,
    pub class_name: &'static str,
    pub label_key: &'static str,
    pub default: &'static str,
    pub presets: &'static [&'static str],
}

/// `TRUST_COLOR_ENTRIES`, in declaration order.
pub static TRUST_COLORS: &[TrustColor] = &[
    TrustColor {
        key: "untrusted",
        class_name: "x-tag-untrusted",
        label_key: "view.settings.appearance.user_colors.trust_levels.visitor",
        default: "#CCCCCC",
        presets: &["#CCCCCC"],
    },
    TrustColor {
        key: "basic",
        class_name: "x-tag-basic",
        label_key: "view.settings.appearance.user_colors.trust_levels.new_user",
        default: "#1778FF",
        presets: &["#1778ff"],
    },
    TrustColor {
        key: "known",
        class_name: "x-tag-known",
        label_key: "view.settings.appearance.user_colors.trust_levels.user",
        default: "#2BCF5C",
        presets: &["#2bcf5c"],
    },
    TrustColor {
        key: "trusted",
        class_name: "x-tag-trusted",
        label_key: "view.settings.appearance.user_colors.trust_levels.known_user",
        default: "#FF7B42",
        presets: &["#ff7b42"],
    },
    TrustColor {
        key: "veteran",
        class_name: "x-tag-veteran",
        label_key: "view.settings.appearance.user_colors.trust_levels.trusted_user",
        default: "#B18FFF",
        presets: &["#b18fff", "#8143e6", "#ff69b4", "#b52626", "#ffd000", "#abcdef"],
    },
    TrustColor {
        key: "vip",
        class_name: "x-tag-vip",
        label_key: "view.settings.appearance.user_colors.trust_levels.vrchat_team",
        default: "#FF2626",
        presets: &["#ff2626"],
    },
    TrustColor {
        key: "troll",
        class_name: "x-tag-troll",
        label_key: "view.settings.appearance.user_colors.trust_levels.nuisance",
        default: "#782F2F",
        presets: &["#782f2f"],
    },
];

/// Looks an entry up by key.
#[must_use]
pub fn trust_color(key: &str) -> Option<&'static TrustColor> {
    TRUST_COLORS.iter().find(|entry| entry.key == key)
}

/// `HEX_COLOR_PATTERN`.
fn is_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7
        && bytes[0] == b'#'
        && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

/// `parseTrustColorSource`: an object as-is, or JSON text parsed into one.
fn parse_color_source(value: Option<&Value>) -> Option<serde_json::Map<String, Value>> {
    match value {
        Some(value @ Value::Object(_)) => value.as_object().cloned(),
        Some(Value::String(text)) => {
            if text.trim().is_empty() {
                return None;
            }
            crate::fileutils::safe_json_parse(text)
                .filter(Value::is_object)
                .and_then(|parsed| parsed.as_object().cloned())
        }
        Some(_) | None => None,
    }
}

/// `normalizeTrustColors`: every key gets a validated, upper-cased colour.
#[must_use]
pub fn normalize_trust_colors(value: Option<&Value>) -> Vec<(&'static str, String)> {
    let source = parse_color_source(value);
    TRUST_COLORS
        .iter()
        .map(|entry| {
            let raw = source
                .as_ref()
                .and_then(|source| source.get(entry.key))
                .map(|value| match value {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                })
                // `source[key] || ''`
                .unwrap_or_default();
            let trimmed = raw.trim();
            let color = if is_hex_color(trimmed) {
                trimmed.to_uppercase()
            } else {
                entry.default.to_owned()
            };
            (entry.key, color)
        })
        .collect()
}

/// `isValidTrustColor`.
#[must_use]
pub fn is_valid_trust_color(value: &str) -> bool {
    is_hex_color(value.trim())
}

/// `resolveTrustColorKey`.
#[must_use]
pub fn resolve_trust_color_key(user: Option<&Value>) -> &'static str {
    let Some(user) = user.filter(|user| user.is_object()) else {
        return "untrusted";
    };
    let truthy = |key: &str| user.get(key).is_some_and(is_truthy);
    if truthy("$isModerator") {
        return "vip";
    }
    if truthy("$isTroll") || truthy("$isProbableTroll") {
        return "troll";
    }
    let class = user
        .get("$trustClass")
        .or_else(|| user.get("trustClass"))
        .map(|value| match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .unwrap_or_default();
    let class_key = class.strip_prefix("x-tag-").unwrap_or(&class);
    trust_color(class_key).map_or("untrusted", |entry| entry.key)
}

/// JS truthiness for the flags the trust logic reads.
fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|value| value != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `getTrustColor`.
#[must_use]
pub fn trust_color_for(user: Option<&Value>, colors: Option<&Value>) -> String {
    let normalized = normalize_trust_colors(colors);
    let key = resolve_trust_color_key(user);
    normalized
        .iter()
        .find(|(entry, _)| *entry == key)
        .map_or_else(
            || {
                normalized
                    .iter()
                    .find(|(entry, _)| *entry == "untrusted")
                    .map(|(_, color)| color.clone())
                    .unwrap_or_default()
            },
            |(_, color)| color.clone(),
        )
}

/// `CUSTOM_THEME_COLOR_PATTERN` (`#?([0-9a-f]{6})`) and the three-digit form.
#[must_use]
pub fn normalize_custom_theme_color(value: &str) -> Option<String> {
    let normalized = value.trim().to_lowercase();
    let digits = normalized.strip_prefix('#').unwrap_or(&normalized);
    if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(format!("#{digits}"));
    }
    let short = normalized
        .strip_prefix('#')
        .filter(|digits| digits.len() == 3 && digits.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let mut out = String::from("#");
    for ch in short.chars() {
        out.push(ch);
        out.push(ch);
    }
    Some(out)
}

/// `normalizeThemeColor`: a preset key, a custom hex colour, or the default.
#[must_use]
pub fn normalize_theme_color(value: &str) -> String {
    let normalized = value.trim().to_lowercase();
    if crate::themes::theme_color(&normalized).is_some() {
        return normalized;
    }
    normalize_custom_theme_color(&normalized).unwrap_or_else(|| crate::themes::DEFAULT_THEME_COLOR_KEY.to_owned())
}

/// A resolved theme colour, preset or custom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedColor {
    pub key: String,
    pub label: String,
    pub swatch: String,
    pub primary: String,
    pub primary_dark: String,
    pub foreground: String,
    pub foreground_dark: String,
    pub ring: String,
    pub ring_dark: String,
}

/// `resolveForeground`: black on a light colour, white on a dark one.
#[must_use]
pub fn resolve_foreground(color: &str) -> String {
    let channel = |from: usize| -> f64 {
        u32::from_str_radix(&color[from..from + 2], 16).map_or(0.0, f64::from)
    };
    if color.len() < 7 {
        return "#ffffff".to_owned();
    }
    let brightness = (channel(1) * 299.0 + channel(3) * 587.0 + channel(5) * 114.0) / 1000.0;
    if brightness >= 128.0 {
        "#000000".to_owned()
    } else {
        "#ffffff".to_owned()
    }
}

/// `resolveThemeColorConfig`.
#[must_use]
pub fn resolve_theme_color(value: &str) -> ResolvedColor {
    let normalized = normalize_theme_color(value);
    if let Some(preset) = crate::themes::theme_color(&normalized) {
        return ResolvedColor {
            key: preset.key.to_owned(),
            label: preset.label.to_owned(),
            swatch: preset.swatch.to_owned(),
            primary: preset.primary.unwrap_or_default().to_owned(),
            primary_dark: preset.primary_dark.unwrap_or_default().to_owned(),
            foreground: preset.foreground.to_owned(),
            foreground_dark: preset.foreground_dark.to_owned(),
            ring: preset.ring.unwrap_or_default().to_owned(),
            ring_dark: preset.ring_dark.unwrap_or_default().to_owned(),
        };
    }
    let foreground = resolve_foreground(&normalized);
    ResolvedColor {
        label: normalized.clone(),
        swatch: normalized.clone(),
        primary: normalized.clone(),
        primary_dark: normalized.clone(),
        foreground: foreground.clone(),
        foreground_dark: foreground,
        ring: normalized.clone(),
        ring_dark: normalized.clone(),
        key: normalized,
    }
}

/// `fallbackLanguageDisplayNames`: the native names the app ships.
pub static LANGUAGE_NAMES: &[(&str, &str)] = &[
    ("afr", "Afrikaans"),
    ("ara", "العربية"),
    ("ase", "American Sign Language"),
    ("asf", "Auslan (Australian Sign Language)"),
    ("ben", "বাংলা"),
    ("bfi", "British Sign Language"),
    ("bul", "български"),
    ("ces", "Čeština"),
    ("cmn", "官话"),
    ("cym", "Cymraeg"),
    ("dan", "Dansk"),
    ("deu", "Deutsch"),
    ("dse", "Nederlandse Gebarentaal"),
    ("ell", "Ελληνικά"),
    ("eng", "English"),
    ("epo", "Esperanto"),
    ("est", "eesti"),
    ("fil", "Filipino"),
    ("fin", "Suomi"),
    ("fra", "Français"),
    ("fsl", "langue des signes française"),
    ("gla", "Gàidhlig"),
    ("gle", "Gaeilge"),
    ("gsg", "Deutsche Gebärdensprache"),
    ("heb", "עברית"),
    ("hin", "हिन्दी"),
    ("hmn", "Hmoob"),
    ("hrv", "hrvatski"),
    ("hun", "Magyar"),
    ("hye", "հայերեն"),
    ("ind", "Bahasa Indonesia"),
    ("isl", "íslenska"),
    ("ita", "Italiano"),
    ("jpn", "日本語"),
    ("jsl", "日本手話"),
    ("kor", "한국어"),
    ("kvk", "한국 수화 언어"),
    ("lav", "Latviešu"),
    ("lit", "lietuvių"),
    ("ltz", "Lëtzebuergesch"),
    ("mar", "मराठी"),
    ("mkd", "македонски"),
    ("mlt", "Malti"),
    ("mri", "Māori"),
    ("msa", "Bahasa Melayu"),
    ("nld", "Nederlands"),
    ("nor", "Norsk"),
    ("nzs", "New Zealand Sign Language"),
    ("pol", "Polski"),
    ("por", "Português"),
    ("ron", "Română"),
    ("rus", "Русский"),
    ("sco", "Scots"),
    ("slk", "slovenčina"),
    ("slv", "slovenščina"),
    ("spa", "Español"),
    ("swe", "Svenska"),
    ("tel", "తెలుగు"),
    ("tha", "ภาษาไทย"),
    ("tok", "toki pona"),
    ("tur", "Türkçe"),
    ("tws", "潮州話"),
    ("ukr", "украї́нська"),
    ("vie", "Tiếng Việt"),
    ("wuu", "吳語"),
    ("yue", "廣東話"),
    ("zho", "中文"),
    ("zxx", "No linguistic content"),
];

#[path = "trust_part.rs"]
mod part;
pub use part::*;
