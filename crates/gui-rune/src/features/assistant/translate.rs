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
    /// `None` while the answer is on its way, or after it failed.
    text: Option<String>,
    /// The line beside the text: which language into which, or what went wrong.
    note: String,
    shown: bool,
    failed: bool,
}

/// Lets the translation command use the assistant for language models.
struct Port<'a>(pub &'a Host);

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
    let same = entries.get_mut(&key).filter(|entry| entry.source == text && !entry.failed);
    if let Some(entry) = same {
        if entry.text.is_some() {
            entry.shown = !entry.shown;
        }
        return;
    }
    let entry = Entry {
        source: text.clone(),
        text: None,
        note: String::new(),
        shown: true,
        failed: false,
    };
    entries.insert(key.clone(), entry);
    let source = text.clone();
    s.backend.call(
        "app__translation_translate",
        move |host| async move { request(host.as_ref(), text).await },
        move |s, result, _tx| {
            land(&mut s.features.assistant.translations, &key, &source, result);
        },
    );
}

fn land(
    translations: &mut Translations,
    key: &str,
    source: &str,
    result: Result<(String, String), String>,
) {
    // The text may have changed while this was on its way.
    let Some(entry) = translations.entries.get_mut(key).filter(|entry| entry.source == source)
    else {
        return;
    };
    match result {
        Ok((text, note)) => {
            entry.text = Some(text);
            entry.note = note;
        }
        Err(error) => {
            let failed = i18n::t("ui.translation.failed", "Could not translate this.");
            entry.note = format!("{failed} {error}");
            entry.failed = true;
        }
    }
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

/// The text that could not be translated, to try again with.
pub(super) fn failed_source<'a>(s: &'a State, key: &str) -> Option<&'a str> {
    let entry = s.features.assistant.translations.entries.get(key)?;
    entry.failed.then_some(entry.source.as_str())
}

/// Whether the answer for `key` is still on its way, for a spinner.
#[must_use]
pub fn translating(s: &State, key: &str) -> bool {
    let entry = s.features.assistant.translations.entries.get(key);
    entry.is_some_and(|entry| entry.text.is_none() && !entry.failed)
}

/// The line that goes beside the text: from which language into which, or why it
/// could not be translated. Views must show this: a failure is reported nowhere else.
#[must_use]
pub fn translation_note<'a>(s: &'a State, key: &str) -> Option<&'a str> {
    let entry = s.features.assistant.translations.entries.get(key)?;
    (entry.shown && (entry.text.is_some() || entry.failed)).then_some(entry.note.as_str())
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

/// An answer that came back as a failure.
#[cfg(test)]
pub(super) fn fail_for_test(s: &mut State, key: &str, source: &str, error: &str) {
    let translations = &mut s.features.assistant.translations;
    let entry = Entry {
        source: source.to_owned(),
        text: None,
        note: String::new(),
        shown: true,
        failed: false,
    };
    translations.entries.insert(key.to_owned(), entry);
    land(translations, key, source, Err(error.to_owned()));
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
            failed: false,
        };
        let entries = &mut s.features.assistant.translations.entries;
        entries.insert("waiting".to_owned(), entry(None, true));
        entries.insert("ready".to_owned(), entry(Some("hello"), true));
        entries.insert("off".to_owned(), entry(Some("hello"), false));
        assert_eq!(translation(&s, "waiting"), None);
        assert_eq!(translation(&s, "ready"), Some("hello"));
        assert_eq!(translation(&s, "off"), None);
    }

    #[test]
    fn a_failure_is_said_beside_the_text_and_can_be_tried_again() {
        let mut s = State::default();
        let translations = &mut s.features.assistant.translations;
        let entry = Entry {
            source: "hola".to_owned(),
            text: None,
            note: String::new(),
            shown: true,
            failed: false,
        };
        translations.entries.insert("bio".to_owned(), entry);
        land(translations, "bio", "hola", Err("no key".to_owned()));
        assert!(translation_note(&s, "bio").is_some_and(|note| note.ends_with("no key")));
        assert!(!translating(&s, "bio"));
        assert_eq!(translation(&s, "bio"), None);
    }
}
