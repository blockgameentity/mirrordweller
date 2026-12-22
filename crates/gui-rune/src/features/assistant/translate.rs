//! Translating a text someone wrote, such as a bio or an announcement, and
//! remembering the result for as long as the app runs.

use std::collections::HashMap;

use rune::Tx;
use vrcx_0_application::discovery::{
    complete_translation, DefaultTranslationModelFuture, OpenAiTranslationFuture,
    OpenAiTranslationPort, OpenAiTranslationRequest, TranslationCompletionError,
    TranslationModelRef, TranslationTranslateInput,
};
use vrcx_0_assistant::LlmTranslateInput;
use vrcx_0_contracts::resolve_config_key;

use crate::backend::Host;
use crate::i18n;
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Translations {
    entries: HashMap<String, Entry>,
}

#[derive(Debug, Clone)]
struct Entry {
    source: String,
    /// `None` while the answer is on its way.
    text: Option<String>,
    /// Which language into which, for the line under a translation.
    note: String,
    shown: bool,
}

/// Lets the translation command use the assistant for language models.
pub(crate) struct Port<'a>(pub &'a Host);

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

/// Whether `text` has anything a translator could work on.
fn can_translate(text: &str) -> bool {
    text.trim().chars().count() >= 2 && text.chars().any(char::is_alphanumeric)
}

/// Translates `text` into the language chosen for bios. Asking again for the
/// same text switches between the original and the translation. `key` names the
/// spot on screen, such as `bio:usr_…`.
pub fn translate(s: &mut State, key: String, text: String, _tx: &mut Tx) {
    if !can_translate(&text) {
        return;
    }
    let entries = &mut s.features.assistant.translations.entries;
    if let Some(entry) = entries.get_mut(&key).filter(|entry| entry.source == text) {
        if entry.text.is_some() {
            entry.shown = !entry.shown;
        }
        return;
    }
    let entry = Entry { source: text.clone(), text: None, note: String::new(), shown: true };
    entries.insert(key.clone(), entry);
    let source = text.clone();
    s.backend.call(
        "app__translation_translate",
        move |host| async move { request(host.as_ref(), text).await },
        move |s, result, _tx| {
            let entries = &mut s.features.assistant.translations.entries;
            // The text may have changed while this was on its way.
            if entries.get(&key).map_or(true, |entry| entry.source != source) {
                return;
            }
            match result {
                Ok((text, note)) => {
                    if let Some(entry) = entries.get_mut(&key) {
                        entry.text = Some(text);
                        entry.note = note;
                    }
                }
                Err(error) => {
                    entries.remove(&key);
                    s.ui.toasts.error(format!(
                        "{} {error}",
                        i18n::t("ui.translation.failed", "Could not translate this.")
                    ));
                }
            }
        },
    );
}

async fn request(host: &Host, text: String) -> Result<(String, String), String> {
    let language = host
        .local_data()
        .config_list_values()
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|row| row.key == resolve_config_key("bioLanguage"))
        .map(|row| row.value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "en".to_owned());
    let input = TranslationTranslateInput {
        text,
        target_language: Some(language.clone()),
        overrides: None,
    };
    let dispatch = host.translate_dispatch(input).await.map_err(|error| error.to_string())?;
    let result = complete_translation(dispatch, &Port(host)).await.map_err(|error| match error {
        TranslationCompletionError::Application(error) => error.to_string(),
        TranslationCompletionError::Port(error) => error,
    })?;
    let text = result.text.trim().to_owned();
    if text.is_empty() {
        return Err(i18n::t("ui.translation.empty", "The translator sent nothing back.").to_string());
    }
    Ok((text, note(result.detected_source_language.as_deref(), &language)))
}

fn language_name(code: &str) -> &str {
    i18n::LANGUAGES.iter().find(|(known, _)| *known == code).map_or(code, |(_, name)| name)
}

fn note(detected: Option<&str>, target: &str) -> String {
    let target = language_name(target);
    match detected.filter(|code| !code.is_empty()) {
        Some(source) => i18n::display_with(
            "translation.source_to_target",
            &[("source", language_name(source)), ("target", target)],
        ),
        None => target.to_owned(),
    }
}

/// Whether the answer for `key` is still on its way, for a spinner.
#[must_use]
pub fn translating(s: &State, key: &str) -> bool {
    s.features.assistant.translations.entries.get(key).is_some_and(|entry| entry.text.is_none())
}

/// The line that goes under a shown translation: from which language into which.
#[must_use]
pub fn translation_note<'a>(s: &'a State, key: &str) -> Option<&'a str> {
    let entry = s.features.assistant.translations.entries.get(key)?;
    (entry.shown && entry.text.is_some()).then_some(entry.note.as_str())
}

/// The translation to show for `key`, if there is one and it is switched on.
#[must_use]
pub fn translation<'a>(s: &'a State, key: &str) -> Option<&'a str> {
    s.features
        .assistant
        .translations
        .entries
        .get(key)
        .filter(|entry| entry.shown)
        .and_then(|entry| entry.text.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_and_single_letters_are_not_worth_translating() {
        assert!(can_translate("こんにちは"));
        assert!(!can_translate("a"));
        assert!(!can_translate("♥ ~ ♥"));
    }

    #[test]
    fn only_a_finished_translation_that_is_switched_on_shows() {
        let mut s = State::default();
        let entry = |text: Option<&str>, shown| Entry {
            source: "hola".to_owned(),
            note: String::new(),
            text: text.map(str::to_owned),
            shown,
        };
        let entries = &mut s.features.assistant.translations.entries;
        entries.insert("waiting".to_owned(), entry(None, true));
        entries.insert("ready".to_owned(), entry(Some("hello"), true));
        entries.insert("off".to_owned(), entry(Some("hello"), false));
        assert_eq!(translation(&s, "waiting"), None);
        assert_eq!(translation(&s, "ready"), Some("hello"));
        assert_eq!(translation(&s, "off"), None);
    }
}
