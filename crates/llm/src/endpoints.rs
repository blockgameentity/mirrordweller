use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use serde_json::Value;
use vrcx_0_contracts::llm::{ChatMessage, LlmEndpointDetectModelsResult, LlmRequestOptions};

use crate::config::{deobfuscate_api_key, normalize_llm_base_url, obfuscate_api_key};
use crate::error::LlmEndpointError;
use crate::ports::{
    LlmConfig, LlmClient, LlmClientFactory, LlmClientInput,
};

mod migration;
mod stored;
mod types;

use stored::{
    default_endpoint_name, endpoint_matches_detect_target, ensure_endpoint, normalize_models,
    random_hex, resolve_endpoint, resolve_reasoning_effort, retain_reasoning_for_models, to_dto,
};
pub use types::{
    LlmEndpointDetectModelsInput, LlmEndpointDto, LlmEndpointUpsertInput, LlmTranslateInput,
    ModelSelection,
};
use types::{ResolvedLlmEndpoint, StoredLlmEndpoint};

const LLM_ENDPOINTS_CONFIG_KEY: &str = "llm.endpoints";
const LLM_FOLLOW_CUSTOM_PROXY_CONFIG_KEY: &str = "llm.followCustomProxy";
const DEFAULT_MODEL_CONFIG_KEY: &str = "assistant.lastSelection";
const LEGACY_MIGRATION_DONE_KEY: &str = "llm.endpoints.legacyMigrated";
const TRANSLATION_ENDPOINT_ID_CONFIG_KEY: &str = "translationEndpointId";
const TRANSLATION_API_TYPE_CONFIG_KEY: &str = "translationAPIType";
const TRANSLATION_API_ENDPOINT_CONFIG_KEY: &str = "translationAPIEndpoint";
const TRANSLATION_API_KEY_CONFIG_KEY: &str = "translationAPIKey";
const TRANSLATION_API_MODEL_CONFIG_KEY: &str = "translationAPIModel";
const DEFAULT_TRANSLATION_SYSTEM_PROMPT: &str =
    "You are a translation assistant. Translate the user message into {targetLang}. Only return the translated text.";

pub(crate) fn translation_system_prompt(custom: Option<&str>, target_lang: &str) -> String {
    custom
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_TRANSLATION_SYSTEM_PROMPT)
        .replace("{targetLang}", target_lang)
}

pub struct LlmEndpoints {
    config: LlmConfig,
    llm_factory: LlmClientFactory,
    custom_proxy_url: Option<String>,
    write_lock: Mutex<()>,
    migrated: AtomicBool,
}

impl LlmEndpoints {
    pub fn new(
        config: LlmConfig,
        llm_factory: LlmClientFactory,
        custom_proxy_url: Option<String>,
    ) -> Self {
        Self {
            config,
            llm_factory,
            custom_proxy_url,
            write_lock: Mutex::new(()),
            migrated: AtomicBool::new(false),
        }
    }

    pub fn list(&self) -> Result<Vec<LlmEndpointDto>, LlmEndpointError> {
        self.ensure_migrated()?;
        Ok(self.load_endpoints()?.into_iter().map(to_dto).collect())
    }

    pub fn upsert(&self, input: LlmEndpointUpsertInput) -> Result<LlmEndpointDto, LlmEndpointError> {
        self.ensure_migrated()?;
        let _guard = self.write_lock.lock().unwrap();
        let mut endpoints = self.load_endpoints()?;
        let base_url = normalize_llm_base_url(&input.base_url);
        if base_url.is_empty() {
            return Err(LlmEndpointError::InvalidEndpoint(
                "LLM endpoint base URL is required.".into(),
            ));
        }
        let models = normalize_models(input.models);
        let id = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("ep_{}", random_hex()));
        let existing = endpoints.iter().find(|endpoint| endpoint.id == id).cloned();
        let api_key = match input.api_key {
            Some(value) => obfuscate_api_key(value.trim()),
            None => existing
                .as_ref()
                .filter(|endpoint| normalize_llm_base_url(&endpoint.base_url) == base_url)
                .map(|endpoint| endpoint.api_key.clone())
                .unwrap_or_default(),
        };
        let name = {
            let name = input.name.trim();
            if name.is_empty() {
                default_endpoint_name(&base_url)
            } else {
                name.to_string()
            }
        };

        let model_reasoning = match input.model_reasoning {
            Some(reasoning) => retain_reasoning_for_models(reasoning, &models),
            None => match &existing {
                Some(endpoint) if normalize_llm_base_url(&endpoint.base_url) == base_url => {
                    retain_reasoning_for_models(endpoint.model_reasoning.clone(), &models)
                }
                _ => Vec::new(),
            },
        };
        let last_detected_at = existing
            .as_ref()
            .filter(|endpoint| {
                endpoint_matches_detect_target(endpoint, &base_url, &deobfuscate_api_key(&api_key))
            })
            .and_then(|endpoint| endpoint.last_detected_at.clone());

        let endpoint = StoredLlmEndpoint {
            id: id.clone(),
            name,
            base_url,
            api_key,
            models,
            model_reasoning,
            last_detected_at,
        };

        if let Some(existing) = endpoints.iter_mut().find(|endpoint| endpoint.id == id) {
            *existing = endpoint.clone();
        } else {
            endpoints.push(endpoint.clone());
        }
        self.save_endpoints(&endpoints)?;
        Ok(to_dto(endpoint))
    }

    pub fn delete(&self, id: &str) -> Result<(), LlmEndpointError> {
        self.ensure_migrated()?;
        let _guard = self.write_lock.lock().unwrap();
        let mut endpoints = self.load_endpoints()?;
        endpoints.retain(|endpoint| endpoint.id != id);
        self.save_endpoints(&endpoints)?;

        let mut selection = self.read_default_model()?;
        if selection.endpoint_id.as_deref() == Some(id) {
            selection.endpoint_id = None;
            selection.model = None;
            self.set_default_model(&selection)?;
        }
        Ok(())
    }

    pub async fn detect_models(
        &self,
        input: LlmEndpointDetectModelsInput,
    ) -> Result<LlmEndpointDetectModelsResult, LlmEndpointError> {
        self.ensure_migrated()?;
        let resolved = self.resolve_detect_target(&input)?;
        let client = self.llm_client(&resolved.base_url, &resolved.api_key, "")?;
        let result = client.list_models().await?;
        let models = normalize_models(result.models);
        let model_reasoning = retain_reasoning_for_models(result.model_reasoning, &models);

        if input.persist.unwrap_or(true) {
            if let Some(id) = input
                .id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                let _guard = self.write_lock.lock().unwrap();
                let mut endpoints = self.load_endpoints()?;
                if let Some(endpoint) = endpoints.iter_mut().find(|endpoint| {
                    endpoint.id == id
                        && endpoint_matches_detect_target(
                            endpoint,
                            &resolved.base_url,
                            &resolved.api_key,
                        )
                }) {
                    endpoint.models = models.clone();
                    endpoint.model_reasoning = model_reasoning.clone();
                    endpoint.last_detected_at = Some(chrono::Utc::now().to_rfc3339());
                    self.save_endpoints(&endpoints)?;
                }
            }
        }

        Ok(LlmEndpointDetectModelsResult {
            models,
            model_reasoning,
        })
    }

    fn resolve(&self, id: &str) -> Result<ResolvedLlmEndpoint, LlmEndpointError> {
        self.ensure_migrated()?;
        let value = self
            .config
            .get_json(LLM_ENDPOINTS_CONFIG_KEY, Value::Null)?;
        let endpoints: Vec<StoredLlmEndpoint> = serde_json::from_value(value).unwrap_or_default();
        let endpoint = endpoints
            .into_iter()
            .find(|endpoint| endpoint.id == id)
            .ok_or_else(|| LlmEndpointError::EndpointRemoved(id.to_string()))?;
        Ok(resolve_endpoint(endpoint))
    }

    pub fn set_follow_custom_proxy(&self, enabled: bool) -> Result<bool, LlmEndpointError> {
        self.config
            .set_bool(LLM_FOLLOW_CUSTOM_PROXY_CONFIG_KEY, enabled)?;
        Ok(enabled)
    }

    pub fn default_model(&self) -> Result<ModelSelection, LlmEndpointError> {
        self.ensure_migrated()?;
        self.read_default_model()
    }

    fn read_default_model(&self) -> Result<ModelSelection, LlmEndpointError> {
        let value = self
            .config
            .get_json(DEFAULT_MODEL_CONFIG_KEY, Value::Null)?;
        Ok(serde_json::from_value(value).unwrap_or_default())
    }

    pub fn set_default_model(
        &self,
        selection: &ModelSelection,
    ) -> Result<(), LlmEndpointError> {
        let value = serde_json::to_value(selection).map_err(|error| {
            LlmEndpointError::Custom(format!("failed to serialize the default model: {error}"))
        })?;
        self.config
            .set_json(DEFAULT_MODEL_CONFIG_KEY, &value)?;
        Ok(())
    }

    pub async fn translate(&self, input: LlmTranslateInput) -> Result<String, LlmEndpointError> {
        let endpoint = self.resolve(&input.endpoint_id)?;
        let model = input.model.trim();
        if model.is_empty() {
            return Err(LlmEndpointError::NotConfigured);
        }
        let prompt = translation_system_prompt(input.prompt.as_deref(), &input.target_lang);
        let client = self.llm_client(&endpoint.base_url, &endpoint.api_key, model)?;
        let options = LlmRequestOptions {
            reasoning_effort: resolve_reasoning_effort(
                &endpoint.base_url,
                &endpoint.model_reasoning,
                model,
                input.reasoning_effort.as_deref().unwrap_or(""),
            ),

        };
        Ok(client
            .complete_chat(
                &[ChatMessage::system(prompt), ChatMessage::user(input.text)],
                &options,
            )
            .await?)
    }

    fn llm_client(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
    ) -> Result<LlmClient, LlmEndpointError> {
        self.llm_factory
            .create(LlmClientInput {
                base_url: base_url.to_string(),
                api_key: api_key.to_string(),
                model: model.to_string(),
                proxy_url: self.explicit_proxy_url()?.map(str::to_string),
            })
            .map_err(LlmEndpointError::from)
    }

    pub fn follow_custom_proxy(&self) -> Result<bool, LlmEndpointError> {
        self.config
            .get_bool(LLM_FOLLOW_CUSTOM_PROXY_CONFIG_KEY, true)
            .map_err(LlmEndpointError::from)
    }

    fn explicit_proxy_url(&self) -> Result<Option<&str>, LlmEndpointError> {
        if self.follow_custom_proxy()? {
            return Ok(self.custom_proxy_url.as_deref());
        }
        Ok(None)
    }

    fn resolve_detect_target(
        &self,
        input: &LlmEndpointDetectModelsInput,
    ) -> Result<ResolvedLlmEndpoint, LlmEndpointError> {
        if let Some(id) = input
            .id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let mut resolved = self.resolve(id)?;
            if let Some(key) = input.api_key.as_deref() {
                resolved.api_key = key.trim().to_string();
            }
            return Ok(resolved);
        }

        let base_url = input
            .base_url
            .as_deref()
            .map(normalize_llm_base_url)
            .unwrap_or_default();
        if base_url.is_empty() {
            return Err(LlmEndpointError::NotConfigured);
        }
        Ok(ResolvedLlmEndpoint {
            base_url,
            api_key: input
                .api_key
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .to_string(),
            model_reasoning: Vec::new(),
        })
    }

    fn load_endpoints(&self) -> Result<Vec<StoredLlmEndpoint>, LlmEndpointError> {
        let value = self
            .config
            .get_json(LLM_ENDPOINTS_CONFIG_KEY, Value::Null)?;
        let mut endpoints: Vec<StoredLlmEndpoint> =
            serde_json::from_value(value).unwrap_or_default();
        for endpoint in &mut endpoints {
            endpoint.base_url = normalize_llm_base_url(&endpoint.base_url);
            endpoint.models = normalize_models(std::mem::take(&mut endpoint.models));
        }
        Ok(endpoints)
    }

    fn save_endpoints(&self, endpoints: &[StoredLlmEndpoint]) -> Result<(), LlmEndpointError> {
        let value = serde_json::to_value(endpoints).map_err(|error| {
            LlmEndpointError::Custom(format!("failed to serialize LLM endpoints: {error}"))
        })?;
        self.config.set_json(LLM_ENDPOINTS_CONFIG_KEY, &value)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
