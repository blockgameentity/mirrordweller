//! Lets the translation command use the assistant for language models.

use vrcx_0_application::discovery::{
    DefaultTranslationModelFuture, OpenAiTranslationFuture, OpenAiTranslationPort,
    OpenAiTranslationRequest, TranslationModelRef,
};
use vrcx_0_assistant::LlmTranslateInput;

use crate::backend::Host;

pub struct Port<'a>(pub &'a Host);

impl OpenAiTranslationPort for Port<'_> {
    type Error = String;

    fn resolve_default_model(&self) -> DefaultTranslationModelFuture<'_, String> {
        Box::pin(async {
            let selection = self
                .0
                .assistant()
                .await?
                .runtime_status()
                .map_err(|error| error.to_string())?
                .last_selection;
            Ok(selection
                .endpoint_id
                .zip(selection.model)
                .filter(|(endpoint, model)| !endpoint.trim().is_empty() && !model.trim().is_empty())
                .map(|(endpoint_id, model)| TranslationModelRef { endpoint_id, model }))
        })
    }

    fn translate(&self, request: OpenAiTranslationRequest) -> OpenAiTranslationFuture<'_, String> {
        Box::pin(async move {
            self.0
                .assistant()
                .await?
                .translate(LlmTranslateInput {
                    endpoint_id: request.endpoint_id,
                    model: request.model,
                    prompt: request.prompt,
                    target_lang: request.target_language,
                    text: request.text,
                    reasoning_effort: request.reasoning_effort,
                })
                .await
                .map_err(|error| error.to_string())
        })
    }
}

