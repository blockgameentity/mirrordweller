use std::time::Duration;

use reqwest::{Client, Proxy};
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub use vrcx_0_contracts::llm::{
    ChatMessage, LlmEndpointDetectModelsResult, LlmModelReasoning, LlmRequestOptions,
};
use vrcx_0_core::proxy::with_remote_dns;

mod responses;

#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("LLM transport error: {}", transport_error_detail(.0))]
    Http(#[from] reqwest::Error),
    #[error("LLM API error ({status}): {message}")]
    Api { status: u16, message: String },
    #[error("LLM not configured")]
    NotConfigured,
}

const OPENROUTER_REASONING_EFFORTS: &[&str] =
    &["max", "xhigh", "high", "medium", "low", "minimal", "none"];
const MAX_RETRIES: u32 = 3;
const MAX_SERVER_RETRY_DELAY: Duration = Duration::from_secs(60);
const QUOTA_EXHAUSTED_MARKERS: &[&str] = &["insufficient_quota", "quota exceeded", "billing"];

#[derive(Clone)]
pub struct LlmClient {
    http: Client,
    request_timeout: Duration,
    base_url: String,
    api_key: String,
    model: String,
}

#[derive(Serialize)]
struct ReasoningRequest {
    effort: String,
}

#[derive(Serialize)]
struct ChatRequestBody<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning: Option<ReasoningRequest>,
}

#[derive(Deserialize)]
struct ChatCompletionResponse {
    #[serde(default)]
    choices: Vec<ChatCompletionChoice>,
}

#[derive(Deserialize, Default)]
struct ChatCompletionChoice {
    #[serde(default)]
    message: ChatCompletionMessage,
}

#[derive(Deserialize, Default)]
struct ChatCompletionMessage {
    #[serde(default)]
    content: Option<String>,
}

#[derive(Deserialize)]
struct ModelsResponse {
    #[serde(default)]
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    reasoning: Option<Value>,
}

impl LlmClient {
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
        proxy_url: Option<&str>,
    ) -> Result<Self, LlmError> {
        Self::with_timeout(
            base_url,
            api_key,
            model,
            proxy_url,
            Duration::from_secs(180),
        )
    }

    fn with_timeout(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
        proxy_url: Option<&str>,
        timeout: Duration,
    ) -> Result<Self, LlmError> {
        let mut builder = Client::builder()
            .connect_timeout(timeout)
            .read_timeout(timeout);
        if let Some(proxy_url) = proxy_url {
            builder = builder.proxy(Proxy::all(with_remote_dns(proxy_url).as_ref())?);
        }
        let http = builder.build()?;
        let base_url = base_url.into();
        Ok(Self {
            http,
            request_timeout: timeout,
            base_url: normalize_base_url(&base_url),
            api_key: api_key.into(),
            model: model.into(),
        })
    }

    /// List the models the configured endpoint advertises (`GET /models`).
    pub async fn list_models(&self) -> Result<LlmEndpointDetectModelsResult, LlmError> {
        let url = format!("{}/models", self.base_url);
        let response = self
            .authorized(self.http.get(&url))
            .timeout(self.request_timeout)
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            let message = response.text().await.unwrap_or_default();
            tracing::warn!(url = %url, status = %status, body = %message, "llm: model fetch failed");
            return Err(LlmError::Api {
                status: status.as_u16(),
                message,
            });
        }
        let body = response.text().await?;
        parse_models_response(&body, status.as_u16()).map_err(|error| {
            tracing::warn!(url = %url, error = %error, body = %body, "llm: model list parse failed");
            error
        })
    }

    /// Apply bearer auth only when a key is configured; local endpoints
    /// (Ollama, LM Studio) accept anonymous requests and reject an empty bearer.
    fn authorized(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.api_key.is_empty() {
            request
        } else {
            request.bearer_auth(&self.api_key)
        }
    }

    /// Request one non-streaming chat completion.
    pub async fn complete_chat(
        &self,
        messages: &[ChatMessage],
        options: &LlmRequestOptions,
    ) -> Result<String, LlmError> {
        if self.uses_responses_api() {
            return self.complete_responses(messages).await;
        }
        let body = ChatRequestBody {
            model: &self.model,
            messages,
            stream: false,
            reasoning: reasoning_request(options),
        };

        let url = format!("{}/chat/completions", self.base_url);
        let response = self
            .send_with_retry(|| {
                self.authorized(self.http.post(&url))
                    .json(&body)
                    .timeout(self.request_timeout)
            })
            .await?;

        let body = response.text().await?;
        parse_chat_completion_content(&body)
    }

    async fn send_with_retry(
        &self,
        build: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, LlmError> {
        let mut attempt = 0;
        loop {
            let (delay, error) = match build().send().await {
                Ok(response) if response.status().is_success() => return Ok(response),
                Ok(response) => {
                    let status = response.status();
                    let headers = response.headers().clone();
                    let message = response.text().await.unwrap_or_default();
                    (
                        retry_delay(status, &headers, &message, attempt),
                        LlmError::Api {
                            status: status.as_u16(),
                            message,
                        },
                    )
                }
                Err(error) if error.is_connect() || (error.is_request() && !error.is_timeout()) => {
                    (Some(backoff_delay(attempt)), error.into())
                }
                Err(error) => return Err(error.into()),
            };
            let Some(delay) = delay.filter(|_| attempt < MAX_RETRIES) else {
                return Err(error);
            };
            tracing::warn!(attempt, delay_ms = delay.as_millis(), %error, "llm: retrying LLM request");
            tokio::time::sleep(delay).await;
            attempt += 1;
        }
    }
}

fn retry_delay(
    status: reqwest::StatusCode,
    headers: &reqwest::header::HeaderMap,
    body: &str,
    attempt: u32,
) -> Option<Duration> {
    let retryable = matches!(status.as_u16(), 408 | 409 | 429) || status.is_server_error();
    if !retryable {
        return None;
    }
    let body = body.to_ascii_lowercase();
    if QUOTA_EXHAUSTED_MARKERS
        .iter()
        .any(|marker| body.contains(marker))
    {
        return None;
    }
    match server_retry_delay(headers) {
        Some(delay) if delay > MAX_SERVER_RETRY_DELAY => None,
        Some(delay) => Some(delay),
        None => Some(backoff_delay(attempt)),
    }
}

fn server_retry_delay(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let header_secs = |name: &str, scale: f64| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<f64>().ok())
            .and_then(|value| Duration::try_from_secs_f64(value / scale).ok())
    };
    header_secs("retry-after-ms", 1000.0).or_else(|| header_secs("retry-after", 1.0))
}

fn backoff_delay(attempt: u32) -> Duration {
    Duration::from_secs(1 << attempt.min(3))
}

pub fn transport_error_detail(error: &reqwest::Error) -> String {
    let kind = if error.is_timeout() {
        Some("timeout")
    } else if error.is_connect() {
        Some("connect")
    } else if error.is_body() {
        Some("body")
    } else if error.is_decode() {
        Some("decode")
    } else if error.is_request() {
        Some("request")
    } else {
        None
    };
    let mut chain = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        let message = cause.to_string();
        if !message.is_empty() && !chain.contains(&message) {
            chain.push_str(": ");
            chain.push_str(&message);
        }
        source = cause.source();
    }
    match kind {
        Some(kind) => format!("{kind}: {chain}"),
        None => chain,
    }
}

fn parse_models_response(
    body: &str,
    status: u16,
) -> Result<LlmEndpointDetectModelsResult, LlmError> {
    let payload: ModelsResponse = serde_json::from_str(body).map_err(|error| LlmError::Api {
        status,
        message: format!("unexpected /models response: {error}"),
    })?;
    let mut models = Vec::new();
    let mut model_reasoning = Vec::new();
    for entry in payload.data {
        let Some(id) = entry.id else {
            continue;
        };
        models.push(id.clone());
        let Some(reasoning) = entry.reasoning.as_ref().and_then(Value::as_object) else {
            continue;
        };
        let supported_efforts = match reasoning.get("supported_efforts") {
            Some(Value::Array(efforts)) => efforts
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect::<Vec<_>>(),
            Some(Value::Null) => OPENROUTER_REASONING_EFFORTS
                .iter()
                .map(|effort| (*effort).to_string())
                .collect(),
            _ => continue,
        };
        if supported_efforts.is_empty() {
            continue;
        }
        model_reasoning.push(LlmModelReasoning {
            model_id: id,
            supported_efforts,
            mandatory: reasoning
                .get("mandatory")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });
    }
    models.sort();
    Ok(LlmEndpointDetectModelsResult {
        models,
        model_reasoning,
    })
}

fn reasoning_request(options: &LlmRequestOptions) -> Option<ReasoningRequest> {
    options
        .reasoning_effort
        .as_ref()
        .filter(|value| !value.is_empty())
        .map(|effort| ReasoningRequest {
            effort: effort.clone(),
        })
}

fn normalize_base_url(raw: &str) -> String {
    raw.trim().trim_end_matches('/').to_string()
}

fn parse_chat_completion_content(body: &str) -> Result<String, LlmError> {
    let payload: ChatCompletionResponse =
        serde_json::from_str(body).map_err(|error| LlmError::Api {
            status: 200,
            message: format!("unexpected chat completion response: {error}"),
        })?;
    non_empty_content(
        payload
            .choices
            .into_iter()
            .find_map(|choice| choice.message.content),
        "chat completion",
    )
}

fn non_empty_content(content: Option<String>, source: &str) -> Result<String, LlmError> {
    content
        .map(|content| content.trim().to_string())
        .filter(|content| !content.is_empty())
        .ok_or_else(|| LlmError::Api {
            status: 200,
            message: format!("unexpected {source} response: missing message content"),
        })
}

#[cfg(test)]
mod tests;
