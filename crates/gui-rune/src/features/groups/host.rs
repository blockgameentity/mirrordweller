//! What the host's answers mean, shared by every page here.

use std::fmt::Display;

use serde::de::DeserializeOwned;
use serde_json::Value;
use vrcx_0_contracts::vrchat_api::VrchatResponse;

/// The body of a successful answer, or the reason VRChat gave.
pub fn unwrap<E: Display>(response: Result<VrchatResponse, E>) -> Result<Value, String> {
    let response = response.map_err(|error| error.to_string())?;
    let body = serde_json::from_str::<Value>(&response.data).unwrap_or(Value::Null);
    if (200..300).contains(&response.status) {
        return Ok(body);
    }
    let reason = body["error"]["message"].as_str().or_else(|| body["error"].as_str());
    Err(reason.map_or_else(|| format!("VRChat answered {}", response.status), str::to_owned))
}

/// A command's input, written with the names React sends.
pub fn input<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|error| error.to_string())
}

/// One `DesktopGroupRuntime` call, answered with the unwrapped body.
macro_rules! group_call {
    ($s:expr, $method:ident, $input:expr, $land:expr) => {{
        let input: serde_json::Value = $input;
        $s.backend.call(
            concat!("group_", stringify!($method)),
            move |host| async move {
                let input = crate::features::groups::host::input(input)?;
                crate::features::groups::host::unwrap(host.groups().$method(input).await)
            },
            $land,
        )
    }};
}
pub(crate) use group_call;

pub fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// The first of `keys` holding a non-empty string.
pub fn first<'a>(value: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().map(|key| str_of(value, key)).find(|text| !text.is_empty()).unwrap_or_default()
}

pub fn strings(value: &Value) -> Vec<String> {
    let items = value.as_array().map(Vec::as_slice).unwrap_or_default();
    items.iter().filter_map(Value::as_str).map(str::to_owned).collect()
}

/// A list answer, bare or under `key`.
pub fn list(value: Value, key: &str) -> Vec<Value> {
    let inner = match value {
        Value::Array(items) => return items,
        Value::Object(mut map) => map.remove(key),
        _ => None,
    };
    match inner {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    }
}

/// "Sat 12-27 2026 20:00" in this machine's time, or the text as it came.
pub fn when(text: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(text).map_or_else(
        |_| text.to_owned(),
        |at| at.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string(),
    )
}
