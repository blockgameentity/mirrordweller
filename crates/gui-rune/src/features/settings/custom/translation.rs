//! The dialog that sets up bio translation: target language, provider, and
//! either a key or a language model.

use rune::{TextEdit, Tx};
use vrcx_0_application::discovery::{
    complete_translation, TranslationCompletionError, TranslationOverrides, TranslationProvider,
    TranslationTranslateInput,
};
use vrcx_0_assistant::LlmEndpointDto;

use super::translation_port::Port;
use super::Open;
use crate::features::settings::save;
use crate::i18n;
use crate::state::State;

const OPENROUTER: &str = "https://openrouter.ai/api/v1";
pub(super) const PROVIDERS: [(&str, &str); 3] = [
    ("google", "dialog.translation_api.mode_google"),
    ("openai", "dialog.translation_api.mode_llm"),
    ("deepl", "dialog.translation_api.mode_deepl"),
];

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub(super) lang: String,
    pub(super) provider: String,
    pub(super) key: TextEdit,
    pub(super) endpoint: String,
    pub(super) model: String,
    pub(super) prompt: TextEdit,
    pub(super) effort: String,
    pub(super) endpoints: Vec<LlmEndpointDto>,
    /// The assistant's model: unknown until asked, then maybe unset.
    pub(super) default: Option<Option<(String, String)>>,
    pub(super) busy: bool,
}

impl Data {
    /// The model named in this dialog, if both halves are.
    pub(super) fn assigned(&self) -> Option<(String, String)> {
        let pair = (self.endpoint.trim().to_owned(), self.model.trim().to_owned());
        (!pair.0.is_empty() && !pair.1.is_empty()).then_some(pair)
    }

    fn resolved(&self) -> Option<(String, String)> {
        self.assigned().or_else(|| self.default.clone().flatten())
    }

    /// The reasoning efforts the chosen model offers. Only OpenRouter has them.
    pub(super) fn efforts(&self) -> Vec<String> {
        let Some((endpoint, model)) = self.resolved() else { return Vec::new() };
        let Some(endpoint) = self.endpoints.iter().find(|known| known.id == endpoint) else {
            return Vec::new();
        };
        if endpoint.base_url.trim().trim_end_matches('/') != OPENROUTER {
            return Vec::new();
        }
        endpoint
            .model_reasoning
            .iter()
            .find(|entry| entry.model_id == model)
            .map(|entry| {
                entry
                    .supported_efforts
                    .iter()
                    .filter(|effort| !effort.is_empty() && !(entry.mandatory && *effort == "none"))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn effort_to_save(&self) -> String {
        if self.provider == "openai" && self.efforts().contains(&self.effort) {
            self.effort.clone()
        } else {
            String::new()
        }
    }
}

pub(super) fn data(s: &mut State) -> &mut Data {
    &mut s.features.settings.custom.integrations.translation
}

pub fn open(s: &mut State, _tx: &mut Tx) {
    let prefs = &s.features.settings.prefs;
    let provider = prefs.str("translationAPIType");
    let provider = if PROVIDERS.iter().any(|(value, _)| *value == provider) {
        provider
    } else {
        "google".to_owned()
    };
    let lang = prefs.str("bioLanguage");
    let mut draft = Data {
        lang: if lang.is_empty() { "en".to_owned() } else { lang },
        provider,
        key: TextEdit::new(prefs.str("translationAPIKey")),
        endpoint: prefs.str("translationEndpointId").trim().to_owned(),
        model: prefs.str("translationAPIModel").trim().to_owned(),
        prompt: TextEdit::new(prefs.str("translationAPIPrompt")),
        effort: prefs.str("translationAPIReasoningEffort"),
        ..Data::default()
    };
    if draft.assigned().is_none() {
        draft.endpoint.clear();
        draft.model.clear();
    }
    *data(s) = draft;
    s.features.settings.custom.open = Open::Translation;
    s.backend.call(
        "app__assistant_endpoint_list",
        |host| async move {
            let assistant = host.assistant().await?;
            let endpoints = assistant.endpoint_list().map_err(|error| error.to_string())?;
            let selection =
                assistant.runtime_status().map_err(|error| error.to_string())?.last_selection;
            let default = selection
                .endpoint_id
                .zip(selection.model)
                .filter(|(endpoint, model)| !endpoint.is_empty() && !model.is_empty());
            Ok::<_, String>((endpoints, default))
        },
        |s, result, _tx| match result {
            Ok((endpoints, default)) => {
                let data = data(s);
                data.endpoints = endpoints;
                data.default = Some(default);
            }
            Err(error) => {
                data(s).default = Some(None);
                s.ui.toasts.error(error);
            }
        },
    );
}

/// Whether the model to translate with is known, saying so if there is none.
fn has_model(s: &mut State) -> bool {
    let data = data(s);
    let missing = data.provider == "openai" && data.resolved().is_none();
    if missing {
        s.ui.toasts.error(i18n::display("dialog.translation_api.msg_no_default_model"));
    }
    !missing
}

pub(super) fn store(s: &mut State, _tx: &mut Tx) {
    if !has_model(s) {
        return;
    }
    let draft = data(s).clone();
    let (endpoint, model) = draft.assigned().unwrap_or_default();
    let lang = if i18n::LANGUAGES.iter().any(|language| language.0 == draft.lang) {
        draft.lang.clone()
    } else {
        "en".to_owned()
    };
    let entries = [
        ("bioLanguage", lang),
        ("translationAPIType", draft.provider.clone()),
        ("translationAPIKey", draft.key.text.trim().to_owned()),
        ("translationEndpointId", endpoint),
        ("translationAPIModel", model),
        ("translationAPIPrompt", draft.prompt.text.clone()),
        ("translationAPIReasoningEffort", draft.effort_to_save()),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .to_vec();
    save::save_then(s, entries, |s, _tx| {
        s.ui.toasts.success(i18n::display("dialog.translation_api.msg_settings_saved"));
    });
    s.features.settings.custom.open = Open::None;
    s.ui.open = None;
}

pub(super) fn test(s: &mut State, _tx: &mut Tx) {
    let draft = data(s).clone();
    let key = draft.key.text.trim().to_owned();
    let needs_key = match draft.provider.as_str() {
        "google" => Some("dialog.translation_api.description"),
        "deepl" => Some("dialog.translation_api.deepl.api_key"),
        _ => None,
    };
    if let Some(message) = needs_key.filter(|_| key.is_empty()) {
        s.ui.toasts.error(i18n::display(message));
        return;
    }
    if draft.busy || !has_model(s) {
        return;
    }
    data(s).busy = true;
    let (endpoint, model) = draft.assigned().unwrap_or_default();
    let effort = draft.effort_to_save();
    let input = TranslationTranslateInput {
        text: "Hello world".to_owned(),
        target_language: Some(draft.lang.clone()),
        overrides: Some(TranslationOverrides {
            enabled: Some(true),
            api_type: Some(match draft.provider.as_str() {
                "openai" => TranslationProvider::OpenAi,
                "deepl" => TranslationProvider::DeepL,
                _ => TranslationProvider::Google,
            }),
            key: Some(key),
            endpoint_id: Some(endpoint),
            model: Some(model),
            prompt: Some(draft.prompt.text.clone()).filter(|prompt| !prompt.is_empty()),
            reasoning_effort: Some(effort).filter(|effort| !effort.is_empty()),
        }),
    };
    s.backend.call(
        "app__translation_translate",
        move |host| async move {
            let dispatch =
                host.translate_dispatch(input).await.map_err(|error| error.to_string())?;
            let result =
                complete_translation(dispatch, &Port(&host)).await.map_err(|error| match error {
                    TranslationCompletionError::Application(error) => error.to_string(),
                    TranslationCompletionError::Port(error) => error,
                })?;
            Ok::<_, String>(!result.text.trim().is_empty())
        },
        |s, result, _tx| {
            data(s).busy = false;
            match result {
                Ok(true) => {
                    s.ui.toasts.success(i18n::display("dialog.translation_api.msg_test_success"));
                }
                Ok(false) => {
                    s.ui.toasts.error(i18n::display("dialog.translation_api.msg_test_failed"));
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

