//! VRChat's config.json as the form edits it.

use serde_json::{Map, Value, json};

/// Sizes VRChat accepts for screenshots; no width means its own default.
pub(super) const SCREENSHOT: [(&str, Option<(u32, u32)>); 4] = [
    ("1280x720 (720p)", Some((1280, 720))),
    ("1920x1080 (1080p Default)", None),
    ("2560x1440 (1440p)", Some((2560, 1440))),
    ("3840x2160 (4K)", Some((3840, 2160))),
];
pub(super) const CAMERA_EXTRA: (&str, Option<(u32, u32)>) =
    ("7680x4320 (8K)", Some((7680, 4320)));
const SPLIT: &str = "picture_output_split_by_date";

pub(super) type Config = Map<String, Value>;

pub(super) fn parse(json: &str) -> Result<Config, String> {
    let mut config = if json.trim().is_empty() {
        Map::new()
    } else {
        match serde_json::from_str(json).map_err(|error| error.to_string())? {
            Value::Object(config) => config,
            _ => return Err("config.json is not a JSON object".into()),
        }
    };
    config.entry(SPLIT).or_insert(Value::Bool(true));
    Ok(config)
}

/// The leading whole number of `value`, as `parseInt` reads it.
fn leading_int(value: &str) -> Option<i64> {
    let value = value.trim_start();
    let (sign, digits) = value.strip_prefix('-').map_or((1, value), |rest| (-1, rest));
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    digits[..end].parse::<i64>().ok().map(|number| sign * number)
}

/// Drops what only restates a default and turns typed numbers into numbers.
pub(super) fn normalize(config: &Config) -> Config {
    let mut normalized = Map::new();
    for (key, value) in config {
        if key == SPLIT {
            if value == &Value::Bool(false) {
                normalized.insert(key.clone(), value.clone());
            }
            continue;
        }
        let value = match value {
            Value::String(text) if text.is_empty() => continue,
            Value::Bool(false) => continue,
            // Folders that start with digits stay folders.
            Value::String(text) if !key.ends_with("folder") && !key.ends_with("directory") => {
                leading_int(text).map_or_else(|| value.clone(), |number| json!(number))
            }
            _ => value.clone(),
        };
        normalized.insert(key.clone(), value);
    }
    normalized
}

/// The file's text, indented with tabs as VRChat writes it.
pub(super) fn serialize(config: &Config) -> Result<String, String> {
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
    serde::Serialize::serialize(&normalize(config), &mut serializer)
        .map_err(|error| error.to_string())?;
    String::from_utf8(out).map_err(|error| error.to_string())
}

pub(super) fn text_of(config: &Config, key: &str) -> String {
    match config.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// The listed size matching `<prefix>_width` and `_height`.
pub(super) fn resolution(config: &Config, prefix: &str) -> &'static str {
    let width = leading_int(&text_of(config, &format!("{prefix}_width")));
    let height = leading_int(&text_of(config, &format!("{prefix}_height")));
    let chosen = width.zip(height);
    SCREENSHOT
        .iter()
        .chain([&CAMERA_EXTRA])
        .find(|(_, size)| size.map(|(w, h)| (i64::from(w), i64::from(h))) == chosen)
        .map_or("", |(name, _)| name)
}

pub(super) fn set_resolution(config: &mut Config, prefix: &str, name: &str) {
    let size = SCREENSHOT
        .iter()
        .chain([&CAMERA_EXTRA])
        .find(|(known, _)| *known == name)
        .and_then(|(_, size)| *size);
    for (suffix, value) in [("width", size.map(|s| s.0)), ("height", size.map(|s| s.1))] {
        let value = value.map_or_else(|| json!(""), |value| json!(value));
        config.insert(format!("{prefix}_{suffix}"), value);
    }
}

/// The size the cache is swept down to, in gigabytes.
pub(super) fn sweep_limit_gb(config: &Config) -> i64 {
    leading_int(&text_of(config, "cache_size")).unwrap_or(30).max(30)
}
