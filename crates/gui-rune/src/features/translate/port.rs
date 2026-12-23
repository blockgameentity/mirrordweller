//! Lets the host's translator use the language models the user has set up.

use vrcx_0_application::discovery::{
    DefaultTranslationModelFuture, OpenAiTranslationFuture, OpenAiTranslationPort,
    OpenAiTranslationRequest, TranslationModelRef,
};
use vrcx_0_llm::LlmTranslateInput;

use crate::backend::Host;

pub struct Port<'a>(pub &'a Host);

impl OpenAiTranslationPort for Port<'_> {
    type Error = String;

    fn resolve_default_model(&self) -> DefaultTranslationModelFuture<'_, String> {
        Box::pin(async {
            let chosen = self.0.llm().default_model().map_err(|error| error.to_string())?;
            Ok(chosen
                .endpoint_id
                .zip(chosen.model)
                .filter(|(endpoint, model)| !endpoint.trim().is_empty() && !model.trim().is_empty())
                .map(|(endpoint_id, model)| TranslationModelRef { endpoint_id, model }))
        })
    }

    fn translate(&self, request: OpenAiTranslationRequest) -> OpenAiTranslationFuture<'_, String> {
        Box::pin(async move {
            self.0
                .llm()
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
