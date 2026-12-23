//! Translating a template while editing it, shortened by a language model when
//! the translation does not fit.

use vrcx_0_application::discovery::{
    complete_translation, TranslationCompletionError, TranslationOverrides, TranslationProvider, TranslationTranslateInput,
};

use crate::features::translate::Port;
use crate::i18n;
use crate::state::State as AppState;

use super::templates::{self, MAX_LENGTH};
use super::config;

const TARGET_KEY: &str = "inviteMessageTranslateTarget";
const SHORTEN_PROMPT: &str = "You are a translation assistant for VRChat invite messages. \
Translate the user message into {targetLang} in at most {maxChars} characters, shortening the \
wording while keeping the meaning. Only return the translated text.";

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Translated {
    pub source: String,
    pub target: String,
    pub text: String,
    pub by_model: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct State {
    /// Translation is switched on in the settings.
    pub enabled: bool,
    pub target: String,
    pub busy: bool,
    pub result: Option<Translated>,
}

/// Reads whether translation is on and the language used last.
pub(super) fn prepare(s: &mut AppState, generation: u64) {
    s.backend.blocking(
        "config_list_values",
        config::read,
        move |s, rows, _tx| {
            let Ok(rows) = rows else { return };
            let Some(state) = templates::translation_of(s, generation) else { return };
            state.enabled = config::get(&rows, "translationAPI") == "true";
            let stored = config::get(&rows, TARGET_KEY);
            let known = i18n::LANGUAGES.iter().any(|language| language.0 == stored);
            state.target = if known { stored.to_owned() } else { "en".to_owned() };
        },
    );
}

pub(super) fn set_target(s: &mut AppState, generation: u64, target: &str) {
    if let Some(state) = templates::translation_of(s, generation) {
        state.target = target.to_owned();
        config::save(s, TARGET_KEY, target.to_owned());
    }
}

pub(super) fn run(s: &mut AppState, generation: u64, source: String, shorten: bool) {
    let Some(state) = templates::translation_of(s, generation) else { return };
    let source = source.trim().to_owned();
    if source.is_empty() || state.busy {
        return;
    }
    state.busy = true;
    let target = state.target.clone();
    let (text, language) = (source.clone(), target.clone());
    let overrides = shorten.then(|| TranslationOverrides {
        prompt: Some(SHORTEN_PROMPT.replace("{maxChars}", &MAX_LENGTH.to_string())),
        ..TranslationOverrides::default()
    });
    s.backend.call(
        "app__translation_translate",
        move |host| async move {
            let input = TranslationTranslateInput {
                text,
                target_language: Some(language),
                overrides,
            };
            let dispatch =
                host.translate_dispatch(input).await.map_err(|error| error.to_string())?;
            complete_translation(dispatch, &Port(&host)).await.map_err(|error| match error {
                TranslationCompletionError::Application(error) => error.to_string(),
                TranslationCompletionError::Port(error) => error,
            })
        },
        move |s, result, _tx| {
            let Some(state) = templates::translation_of(s, generation) else { return };
            state.busy = false;
            match result {
                Ok(result) => {
                    state.result = Some(Translated {
                        source,
                        target,
                        text: result.text.trim().to_owned(),
                        by_model: result.provider == TranslationProvider::OpenAi,
                    });
                }
                Err(_) => {
                    s.ui.toasts.error(i18n::display("dialog.invite_message.translate.failed"));
                }
            }
        },
    );
}
