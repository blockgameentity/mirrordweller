use serde::{Deserialize, Serialize};
use specta::Type;
use vrcx_0_contracts::llm::LlmModelReasoning;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StoredLlmEndpoint {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) base_url: String,
    pub(super) api_key: String,
    #[serde(default)]
    pub(super) models: Vec<String>,
    #[serde(default)]
    pub(super) model_reasoning: Vec<LlmModelReasoning>,
    #[serde(default)]
    pub(super) last_detected_at: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct ResolvedLlmEndpoint {
    pub base_url: String,
    pub api_key: String,
    pub model_reasoning: Vec<LlmModelReasoning>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LlmEndpointDto {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub has_key: bool,
    pub models: Vec<String>,
    pub model_reasoning: Vec<LlmModelReasoning>,
    pub last_detected_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LlmEndpointUpsertInput {
    pub id: Option<String>,
    pub name: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub models: Vec<String>,
    pub model_reasoning: Option<Vec<LlmModelReasoning>>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LlmEndpointDetectModelsInput {
    pub id: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub persist: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelSelection {
    pub endpoint_id: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LlmTranslateInput {
    pub endpoint_id: String,
    pub model: String,
    pub text: String,
    pub target_lang: String,
    pub prompt: Option<String>,
    pub reasoning_effort: Option<String>,
}
