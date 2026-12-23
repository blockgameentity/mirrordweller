//! The host's theme projections, read the same way from a command's answer and
//! from an event.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Installed {
    pub theme_id: String,
    pub theme_name: String,
    pub version: String,
    pub dark_mode: bool,
    pub accent_mode: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Update {
    pub theme_id: String,
    pub installed_version: String,
    pub latest_version: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Community {
    pub revision: u64,
    pub enabled: bool,
    pub installed_theme: Option<Installed>,
    pub installed_themes: Vec<Installed>,
    pub installed_css_snapshot: String,
    pub override_css: String,
    pub override_css_enabled: bool,
    pub updates: Vec<Update>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Source {
    /// `files` or `folder`.
    pub kind: String,
    pub paths: Vec<String>,
    pub folder_path: String,
    pub rotation_interval_minutes: u16,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    pub mode: String,
    pub provider_id: Option<String>,
    pub image_url: String,
    pub image_path: Option<String>,
    pub image_count: Option<u32>,
    pub title: String,
    pub author: String,
    pub license: String,
    pub source: String,
    pub resolved_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Background {
    pub revision: u64,
    pub enabled: bool,
    /// `off`, `daily` or `custom`.
    pub mode: String,
    pub provider_id: String,
    pub custom_source: Option<Source>,
    pub snapshot: Option<Snapshot>,
    pub error: Option<String>,
}

/// A host answer as the local shape.
pub fn read<T: serde::de::DeserializeOwned>(value: impl Serialize) -> Result<T, String> {
    serde_json::to_value(value)
        .and_then(serde_json::from_value::<T>)
        .map_err(|error| error.to_string())
}

/// An event payload as the local shape.
#[must_use]
pub fn from_event<T: serde::de::DeserializeOwned>(payload: &Value) -> Option<T> {
    T::deserialize(payload).map_err(|error| tracing::warn!(%error, "theme event")).ok()
}
