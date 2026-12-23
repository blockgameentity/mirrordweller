use vrcx_0_contracts::llm::LlmModelReasoning;

use super::types::{LlmEndpointDto, ResolvedLlmEndpoint, StoredLlmEndpoint};
use crate::config::{deobfuscate_api_key, normalize_llm_base_url, obfuscate_api_key};

pub(super) fn to_dto(endpoint: StoredLlmEndpoint) -> LlmEndpointDto {
    let api_key = deobfuscate_api_key(&endpoint.api_key);
    LlmEndpointDto {
        id: endpoint.id,
        name: endpoint.name,
        base_url: endpoint.base_url,
        has_key: !api_key.is_empty(),
        api_key,
        models: endpoint.models,
        model_reasoning: endpoint.model_reasoning,
        last_detected_at: endpoint.last_detected_at,
    }
}

pub(super) fn resolve_endpoint(endpoint: StoredLlmEndpoint) -> ResolvedLlmEndpoint {
    ResolvedLlmEndpoint {
        base_url: normalize_llm_base_url(&endpoint.base_url),
        api_key: deobfuscate_api_key(&endpoint.api_key),
        model_reasoning: endpoint.model_reasoning,
    }
}

pub(super) fn endpoint_matches_detect_target(
    endpoint: &StoredLlmEndpoint,
    base_url: &str,
    api_key: &str,
) -> bool {
    normalize_llm_base_url(&endpoint.base_url) == normalize_llm_base_url(base_url)
        && deobfuscate_api_key(&endpoint.api_key) == api_key
}

pub(super) fn ensure_endpoint(
    endpoints: &mut Vec<StoredLlmEndpoint>,
    fallback_name: &str,
    base_url: &str,
    api_key: &str,
    model: &str,
) -> String {
    let model = model.trim();
    if let Some(endpoint) = endpoints
        .iter_mut()
        .find(|endpoint| normalize_llm_base_url(&endpoint.base_url) == base_url)
    {
        if !api_key.trim().is_empty() && endpoint.api_key.is_empty() {
            endpoint.api_key = obfuscate_api_key(api_key.trim());
        }
        if !model.is_empty() && !endpoint.models.iter().any(|value| value == model) {
            endpoint.models.push(model.to_string());
            endpoint.models = normalize_models(std::mem::take(&mut endpoint.models));
        }
        return endpoint.id.clone();
    }

    let mut models = Vec::new();
    if !model.is_empty() {
        models.push(model.to_string());
    }
    let id = format!("ep_{}", random_hex());
    endpoints.push(StoredLlmEndpoint {
        id: id.clone(),
        name: {
            let name = default_endpoint_name(base_url);
            if name == "LLM Endpoint" {
                fallback_name.to_string()
            } else {
                name
            }
        },
        base_url: base_url.to_string(),
        api_key: obfuscate_api_key(api_key.trim()),
        models,
        model_reasoning: Vec::new(),
        last_detected_at: None,
    });
    id
}

pub(super) fn default_endpoint_name(base_url: &str) -> String {
    let trimmed = base_url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let host = trimmed.split('/').next().unwrap_or("").trim();
    if host.is_empty() {
        "LLM Endpoint".into()
    } else {
        host.to_string()
    }
}

pub(super) fn normalize_models(models: Vec<String>) -> Vec<String> {
    let mut models: Vec<String> = models
        .into_iter()
        .map(|model| model.trim().to_string())
        .filter(|model| !model.is_empty())
        .collect();
    models.sort();
    models.dedup();
    models
}

pub(super) fn retain_reasoning_for_models(
    reasoning: Vec<LlmModelReasoning>,
    models: &[String],
) -> Vec<LlmModelReasoning> {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    reasoning
        .into_iter()
        .filter(|r| models.iter().any(|m| m == &r.model_id) && seen.insert(r.model_id.clone()))
        .collect()
}

pub(super) fn resolve_reasoning_effort(
    base_url: &str,
    model_reasoning: &[LlmModelReasoning],
    model: &str,
    stored_effort: &str,
) -> Option<String> {
    if normalize_llm_base_url(base_url) != "https://openrouter.ai/api/v1"
        || stored_effort.is_empty()
    {
        return None;
    }
    let reasoning = model_reasoning.iter().find(|r| r.model_id == model)?;
    valid_reasoning_efforts(reasoning)
        .iter()
        .any(|effort| effort == stored_effort)
        .then(|| stored_effort.to_string())
}

fn valid_reasoning_efforts(reasoning: &LlmModelReasoning) -> Vec<String> {
    reasoning
        .supported_efforts
        .iter()
        .filter(|effort| !effort.is_empty())
        .filter(|effort| !reasoning.mandatory || !is_reasoning_disabling_effort(effort))
        .cloned()
        .collect()
}

fn is_reasoning_disabling_effort(effort: &str) -> bool {
    effort == "none"
}

pub(super) fn random_hex() -> String {
    let mut bytes = [0u8; 12];
    if getrandom::fill(&mut bytes).is_err() {
        return "000000000000".into();
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
