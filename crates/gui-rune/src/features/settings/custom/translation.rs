//! The dialog that sets up bio translation: target language, provider, and API key.

use rune::{TextEdit, Tx};
use vrcx_0_application::discovery::{
    complete_translation, TranslationCompletionError, TranslationOverrides, TranslationProvider,
    TranslationTranslateInput,
};

use super::Open;
use crate::features::settings::save;
use crate::features::translate::Port;
use crate::i18n;
use crate::state::State;

pub(super) const PROVIDERS: [(&str, &str); 2] = [
    ("google", "dialog.translation_api.mode_google"),
    ("deepl", "dialog.translation_api.mode_deepl"),
];

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub(super) lang: String,
    pub(super) provider: String,
    pub(super) key: TextEdit,
    pub(super) busy: bool,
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
    *data(s) = Data {
        lang: if lang.is_empty() { "en".to_owned() } else { lang },
        provider,
        key: TextEdit::new(prefs.str("translationAPIKey")),
        busy: false,
    };
    s.features.settings.custom.open = Open::Translation;
}

pub(super) fn store(s: &mut State, _tx: &mut Tx) {
    let draft = data(s).clone();
    let lang = if i18n::LANGUAGES.iter().any(|language| language.0 == draft.lang) {
        draft.lang.clone()
    } else {
        "en".to_owned()
    };
    let entries = [
        ("bioLanguage", lang),
        ("translationAPIType", draft.provider.clone()),
        ("translationAPIKey", draft.key.text.trim().to_owned()),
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
    if draft.busy {
        return;
    }
    data(s).busy = true;
    let input = TranslationTranslateInput {
        text: "Hello world".to_owned(),
        target_language: Some(draft.lang.clone()),
        overrides: Some(TranslationOverrides {
            enabled: Some(true),
            api_type: Some(match draft.provider.as_str() {
                "deepl" => TranslationProvider::DeepL,
                _ => TranslationProvider::Google,
            }),
            key: Some(key),
            endpoint_id: None,
            model: None,
            prompt: None,
            reasoning_effort: None,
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
