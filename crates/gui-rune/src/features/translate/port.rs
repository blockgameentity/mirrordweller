//! OpenAI/LLM translation has been removed; return an error if an old config
//! still selects the LLM provider.

use vrcx_0_application::discovery::{
    DefaultTranslationModelFuture, OpenAiTranslationFuture, OpenAiTranslationPort,
    OpenAiTranslationRequest,
};

use crate::backend::Host;

const REMOVED_MESSAGE: &str =
    "LLM translation has been removed. Select Google or DeepL in Translation settings.";

pub struct Port<'a>(pub &'a Host);

impl OpenAiTranslationPort for Port<'_> {
    type Error = String;

    fn resolve_default_model(&self) -> DefaultTranslationModelFuture<'_, String> {
        Box::pin(async { Err(REMOVED_MESSAGE.to_owned()) })
    }

    fn translate(&self, _request: OpenAiTranslationRequest) -> OpenAiTranslationFuture<'_, String> {
        Box::pin(async { Err(REMOVED_MESSAGE.to_owned()) })
    }
}
