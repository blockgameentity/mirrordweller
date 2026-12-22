//! The assistant's records as the host serialises them, for both the live
//! events and the stored transcript.

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entity {
    /// `user` or `world`.
    pub kind: String,
    pub id: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Point {
    pub key: String,
    pub value: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Chart {
    pub kind: String,
    /// `hourOfDay`, `dayOfWeek` or `label`.
    pub axis: String,
    pub subject: Option<String>,
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Screenshots {
    pub total: i64,
    pub ids: Vec<String>,
    pub filter: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Field {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FavoriteGroup {
    pub name: String,
    pub display_name: String,
}

impl FavoriteGroup {
    pub fn label(&self) -> &str {
        if self.display_name.is_empty() {
            &self.name
        } else {
            &self.display_name
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MoveItem {
    pub entity_id: String,
    pub name: Option<String>,
    pub source: Option<FavoriteGroup>,
    /// `wouldMove`, `alreadyInTarget` or `notFavorited`.
    pub status: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FavoriteMove {
    /// `world`, `friend` or `avatar`.
    pub kind: String,
    pub target: FavoriteGroup,
    pub items: Vec<MoveItem>,
}

impl FavoriteMove {
    pub fn moving(&self) -> usize {
        self.items.iter().filter(|item| item.status == "wouldMove").count()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Approval {
    pub id: String,
    pub tool_call_id: String,
    pub fields: Vec<Field>,
    pub favorite_move: Option<FavoriteMove>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Candidate {
    pub user_id: String,
    pub display_name: String,
    pub is_friend: bool,
    pub encounter_count: i64,
    pub last_seen: String,
}

/// What a finished tool call reports, live or stored.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ToolOutcome {
    pub tool_call_id: String,
    pub ok: bool,
    pub denied: bool,
    pub summary: String,
    pub entities: Vec<Entity>,
    pub charts: Vec<Chart>,
    pub screenshots: Option<Screenshots>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StoredCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StoredMessage {
    pub id: String,
    /// `user`, `assistant`, `tool_call` or `tool_result`.
    pub role: String,
    pub content: String,
    pub tool_call: Option<StoredCall>,
    pub tool_result: Option<ToolOutcome>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Turn {
    pub turn_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StoredSession {
    pub id: String,
    pub messages: Vec<StoredMessage>,
    pub active_turn: Option<Turn>,
    pub pending_approval: Option<Approval>,
    pub endpoint_id: Option<String>,
    pub model: Option<String>,
    pub playbook_mode: String,
    pub entity_panel_open: bool,
    pub surfaced_entities: Vec<Entity>,
}
