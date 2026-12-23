use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde_json::Value;
use vrcx_0_contracts::llm::{ChatMessage, LlmEndpointDetectModelsResult, LlmRequestOptions};

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PortError {
    #[error("Database error: {0}")]
    Database(String),
    #[error("IO error: {0}")]
    Io(String),
    #[error("JSON error: {0}")]
    Json(String),
    #[error("Invalid data: {0}")]
    InvalidData(String),
    #[error("{0}")]
    Custom(String),
}

pub type PortResult<T> = Result<T, PortError>;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LlmClientError {
    #[error("LLM transport error: {0}")]
    Http(String),
    #[error("LLM API error ({status}): {message}")]
    Api { status: u16, message: String },
    #[error("LLM not configured")]
    NotConfigured,
}

pub struct LlmClientInput {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub proxy_url: Option<String>,
}

pub type LlmFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, LlmClientError>> + Send + 'a>>;

pub trait LlmClientPort: Send + Sync {
    fn list_models(&self) -> LlmFuture<'_, LlmEndpointDetectModelsResult>;

    fn complete_chat<'a>(
        &'a self,
        messages: &'a [ChatMessage],
        options: &'a LlmRequestOptions,
    ) -> LlmFuture<'a, String>;
}

pub trait LlmClientFactoryPort: Send + Sync {
    fn create(
        &self,
        input: LlmClientInput,
    ) -> Result<Arc<dyn LlmClientPort>, LlmClientError>;
}

pub type LlmClient = Arc<dyn LlmClientPort>;
pub type LlmClientFactory = Arc<dyn LlmClientFactoryPort>;

pub trait LlmConfigPort: Send + Sync {
    fn get_bool(&self, key: &str, default: bool) -> PortResult<bool>;
    fn set_bool(&self, key: &str, value: bool) -> PortResult<()>;
    fn get_string(&self, key: &str, default: &str) -> PortResult<String>;
    fn set_string(&self, key: &str, value: &str) -> PortResult<()>;
    fn get_json(&self, key: &str, default: Value) -> PortResult<Value>;
    fn set_json(&self, key: &str, value: &Value) -> PortResult<()>;
}

pub type LlmConfig = Arc<dyn LlmConfigPort>;
