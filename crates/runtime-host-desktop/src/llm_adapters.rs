use std::sync::Arc;

use serde_json::Value;
use vrcx_0_application_core::ConfigStore;
use vrcx_0_contracts::llm::{ChatMessage, LlmEndpointDetectModelsResult, LlmRequestOptions};
use vrcx_0_integrations::llm::{transport_error_detail, LlmClient, LlmError};
use vrcx_0_llm::{
    LlmClientError, LlmClientFactoryPort, LlmClientInput, LlmClientPort, LlmConfigPort, LlmFuture,
    PortError, PortResult,
};

pub(crate) struct DesktopLlmClientFactory;

impl LlmClientFactoryPort for DesktopLlmClientFactory {
    fn create(&self, input: LlmClientInput) -> Result<Arc<dyn LlmClientPort>, LlmClientError> {
        LlmClient::new(
            input.base_url,
            input.api_key,
            input.model,
            input.proxy_url.as_deref(),
        )
        .map(|inner| Arc::new(DesktopLlmClient { inner }) as Arc<dyn LlmClientPort>)
        .map_err(llm_error)
    }
}

struct DesktopLlmClient {
    inner: LlmClient,
}

impl LlmClientPort for DesktopLlmClient {
    fn list_models(&self) -> LlmFuture<'_, LlmEndpointDetectModelsResult> {
        Box::pin(async { self.inner.list_models().await.map_err(llm_error) })
    }

    fn complete_chat<'a>(
        &'a self,
        messages: &'a [ChatMessage],
        options: &'a LlmRequestOptions,
    ) -> LlmFuture<'a, String> {
        Box::pin(async {
            self.inner
                .complete_chat(messages, options)
                .await
                .map_err(llm_error)
        })
    }
}

pub(crate) struct DesktopLlmConfigAdapter {
    config: Arc<dyn ConfigStore>,
}

impl DesktopLlmConfigAdapter {
    pub(crate) fn new(config: Arc<dyn ConfigStore>) -> Self {
        Self { config }
    }
}

impl LlmConfigPort for DesktopLlmConfigAdapter {
    fn get_bool(&self, key: &str, default: bool) -> PortResult<bool> {
        self.config.get_bool(key, default).map_err(port_error)
    }

    fn set_bool(&self, key: &str, value: bool) -> PortResult<()> {
        self.config.set_bool(key, value).map_err(port_error)
    }

    fn get_string(&self, key: &str, default: &str) -> PortResult<String> {
        self.config.get_string(key, default).map_err(port_error)
    }

    fn set_string(&self, key: &str, value: &str) -> PortResult<()> {
        self.config.set_string(key, value).map_err(port_error)
    }

    fn get_json(&self, key: &str, default: Value) -> PortResult<Value> {
        self.config.get_json(key, default).map_err(port_error)
    }

    fn set_json(&self, key: &str, value: &Value) -> PortResult<()> {
        self.config.set_json(key, value).map_err(port_error)
    }
}

fn port_error(error: vrcx_0_application_core::Error) -> PortError {
    use vrcx_0_application_core::Error;

    match error {
        Error::Database(message) | Error::Sqlite { message, .. } => PortError::Database(message),
        Error::Io(error) => PortError::Io(error.to_string()),
        Error::Json(error) => PortError::Json(error.to_string()),
        Error::PersistenceInvalidData(message) => PortError::InvalidData(message),
        Error::Custom(message) => PortError::Custom(message),
        other => PortError::Custom(other.to_string()),
    }
}

fn llm_error(error: LlmError) -> LlmClientError {
    match error {
        LlmError::Http(error) => LlmClientError::Http(transport_error_detail(&error)),
        LlmError::Api { status, message } => LlmClientError::Api { status, message },
        LlmError::NotConfigured => LlmClientError::NotConfigured,
    }
}
