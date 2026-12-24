use serde::{Deserialize, Serialize};
use vrcx_0_core::FavoriteEntityKind;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteLocalInput {
    pub kind: FavoriteEntityKind,
    pub entity_id: String,
    pub group: String,
    #[serde(default)]
    pub action: FavoriteAction,
    #[serde(default = "default_true")]
    pub dry_run: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteOutput {
    pub kind: FavoriteEntityKind,
    pub entity_id: String,
    pub group: String,
    pub action: FavoriteAction,
    pub dry_run: bool,
    pub affected_rows: i64,
    pub caveats: Vec<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FavoriteAction {
    #[default]
    Add,
    Remove,
}
