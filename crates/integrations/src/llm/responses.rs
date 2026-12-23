//! OpenAI's own endpoint is asked through its responses API.

use serde::Serialize;
use serde_json::{json, Value};

use super::{non_empty_content, ChatMessage, LlmClient, LlmError};

#[derive(Serialize)]
struct ResponsesRequestBody<'a> {
    model: &'a str,
    input: Vec<Value>,
    stream: bool,
    store: bool,
}

impl LlmClient {
    pub(super) fn uses_responses_api(&self) -> bool {
        self.base_url == "https://api.openai.com/v1"
    }

    pub(super) async fn complete_responses(
        &self,
        messages: &[ChatMessage],
    ) -> Result<String, LlmError> {
        let body = ResponsesRequestBody {
            model: &self.model,
            input: messages
                .iter()
                .map(|message| json!({ "role": message.role, "content": message.content }))
                .collect(),
            stream: false,
            store: false,
        };
        let url = format!("{}/responses", self.base_url);
        let response = self
            .send_with_retry(|| {
                self.authorized(self.http.post(&url))
                    .json(&body)
                    .timeout(self.request_timeout)
            })
            .await?;
        let body = response.text().await?;
        let response = serde_json::from_str(&body).map_err(|error| LlmError::Api {
            status: 200,
            message: format!("unexpected responses API response: {error}"),
        })?;
        non_empty_content(Some(response_text(&response)?), "responses API")
    }
}

fn response_text(response: &Value) -> Result<String, LlmError> {
    let unexpected = |message: String| LlmError::Api {
        status: 200,
        message,
    };
    let output = response
        .get("output")
        .and_then(Value::as_array)
        .ok_or_else(|| unexpected("unexpected responses API response: missing output".into()))?;
    let stopped_early = response.get("status").and_then(Value::as_str) == Some("incomplete");
    let reason = response
        .pointer("/incomplete_details/reason")
        .and_then(Value::as_str);
    if stopped_early && reason != Some("max_output_tokens") {
        return Err(unexpected(format!(
            "responses API returned an incomplete response: {}",
            response["incomplete_details"]
        )));
    }
    Ok(output
        .iter()
        .filter(|item| item.get("type").and_then(Value::as_str) == Some("message"))
        .filter_map(|item| item.get("content").and_then(Value::as_array))
        .flatten()
        .filter(|part| part.get("type").and_then(Value::as_str) == Some("output_text"))
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect())
}

#[cfg(test)]
mod tests;
