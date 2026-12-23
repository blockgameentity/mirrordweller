//! Typing a message, translating it first when asked, and sending it.

use rune::{Key, KeyEvent, TextEdit, Tx};
use vrcx_0_application::discovery::{
    complete_translation, DefaultTranslationModelFuture, OpenAiTranslationFuture,
    OpenAiTranslationPort, OpenAiTranslationRequest, TranslationCompletionError,
    TranslationModelRef, TranslationOverrides, TranslationTranslateInput,
};
use vrcx_0_application_game::chatbox::{ChatboxSendOutcome, CHATBOX_LIMITS};
use vrcx_0_assistant::LlmTranslateInput;

use super::{edit, model};
use crate::backend::Host;
use crate::i18n;
use crate::state::State;

const TARGET_KEY: &str = "chatboxTranslateTarget";
const ON_KEY: &str = "chatboxTranslateEnabled";
const HISTORY_LIMIT: usize = 20;
const SHORTEN_PROMPT: &str = "You are a translation assistant for a VRChat chatbox. Translate the user message into {targetLang} in at most {maxChars} characters, shortening the wording while keeping the meaning. Only return the translated text.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    Translate,
    Shorten,
    Send,
}

#[derive(Debug, Clone)]
pub struct Translation {
    pub source: String,
    pub text: String,
    /// From a language model, so it can be asked to shorten.
    pub llm: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Composer {
    pub input: TextEdit,
    history: Vec<String>,
    history_index: Option<usize>,
    pub typing: bool,
    pub target: String,
    pub translate_on: bool,
    pub translation_enabled: bool,
    pub translation: Option<Translation>,
    pub busy: Option<Busy>,
}

impl Composer {
    pub fn translating(&self) -> bool {
        self.translation_enabled && self.translate_on
    }

    pub fn target(&self) -> &str {
        if i18n::LANGUAGES.iter().any(|(code, _)| *code == self.target) {
            &self.target
        } else {
            "en"
        }
    }

    /// Steps through sent messages; false when there is nothing to step to.
    fn recall(&mut self, older: bool) -> bool {
        if self.history.is_empty() {
            return false;
        }
        let len = self.history.len();
        let current = self.history_index.unwrap_or(len);
        let next = if older { current.saturating_sub(1) } else { (current + 1).min(len) };
        self.history_index = (next < len).then_some(next);
        let text = self.history.get(next).cloned().unwrap_or_default();
        let end = text.len();
        self.input.replace_text(text);
        self.input.set_caret(end);
        true
    }

    fn remember(&mut self, source: String) {
        self.history.retain(|entry| *entry != source);
        self.history.push(source);
        let extra = self.history.len().saturating_sub(HISTORY_LIMIT);
        self.history.drain(..extra);
        self.history_index = None;
    }
}

fn slice(s: &mut State) -> &mut Composer {
    &mut s.features.tools.chatbox.composer
}

pub fn load(s: &State) {
    super::super::common::read_config(s, |s, rows, _tx| {
        use super::super::common::stored;
        let composer = slice(s);
        composer.translation_enabled = stored(&rows, "translationAPI") == Some("true");
        composer.translate_on = stored(&rows, ON_KEY) == Some("true");
        composer.target = stored(&rows, TARGET_KEY).unwrap_or("en").to_owned();
    });
}

pub fn set_target(s: &mut State, code: &str) {
    slice(s).target = code.to_owned();
    slice(s).translation = None;
    super::super::common::write_config(s, TARGET_KEY, code);
}

pub fn set_translate_on(s: &mut State, on: bool) {
    slice(s).translate_on = on;
    slice(s).translation = None;
    super::super::common::write_config(s, ON_KEY, if on { "true" } else { "false" });
}

/// Shows or hides the typing indicator in game.
pub fn set_typing(s: &mut State, typing: bool) {
    if slice(s).typing == typing {
        return;
    }
    slice(s).typing = typing;
    s.backend.blocking(
        "app__chatbox_typing_set",
        move |host| {
            host.chatbox().set_typing(typing);
            Ok::<_, String>(())
        },
        |_, _, _| {},
    );
}

/// A message sent as typed stops at the limit of the in-game chatbox.
fn cap(composer: &mut Composer) {
    // Text to be translated may be longer than what is sent.
    if !composer.translating() {
        edit::cap(&mut composer.input, CHATBOX_LIMITS.max_chars);
    }
}

/// The box was edited.
pub fn changed(s: &mut State) {
    slice(s).translation = None;
    cap(slice(s));
    let typing = !slice(s).input.text.trim().is_empty();
    set_typing(s, typing);
}

pub fn key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let composer = slice(s);
    if composer.input.is_composing() {
        return false;
    }
    let (from, to) = composer.input.range();
    let at_start = from == 0 && to == 0;
    let at_end = from == composer.input.text.len();
    let recalled = match event.key {
        Key::Up if at_start => composer.recall(true),
        Key::Down if at_end && composer.history_index.is_some() => composer.recall(false),
        Key::Enter if !event.mods.shift => {
            submit(s, tx);
            return true;
        }
        _ => false,
    };
    if recalled {
        changed(s);
    }
    recalled
}

/// Enter or the button: translate first when that is on, else send.
pub fn submit(s: &mut State, tx: &mut Tx) {
    if slice(s).busy.is_some() {
        return;
    }
    if slice(s).translating() {
        translate(s);
        return;
    }
    let text = slice(s).input.text.clone();
    if !text.trim().is_empty() {
        send(s, text.clone(), text, tx);
    }
}

/// Sends `message`; `source` is what the history keeps.
pub fn send(s: &mut State, message: String, source: String, _tx: &mut Tx) {
    if slice(s).busy.is_some() {
        return;
    }
    slice(s).busy = Some(Busy::Send);
    s.backend.blocking(
        "app__chatbox_send",
        move |host| host.chatbox().send_manual(&message),
        move |s, result, _tx| sent(s, source, result),
    );
}

fn sent(s: &mut State, source: String, result: Result<ChatboxSendOutcome, String>) {
    slice(s).busy = None;
    match result {
        Ok(ChatboxSendOutcome::Sent { .. }) => {
            slice(s).remember(source);
            slice(s).input = TextEdit::default();
            slice(s).translation = None;
            set_typing(s, false);
        }
        Ok(ChatboxSendOutcome::Paused { reason }) => {
            let reason = serde_json::to_value(reason)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default();
            s.ui.toasts.error(model::pause_hint(&reason));
        }
        Ok(ChatboxSendOutcome::Empty) => {}
        Err(error) => s.ui.toasts.error(format!(
            "{}: {error}",
            i18n::display("view.tools.chatbox.composer.send_failed")
        )),
    }
}

pub fn translate(s: &mut State) {
    let composer = slice(s);
    let source = composer.input.text.trim().to_owned();
    if source.is_empty() || composer.busy.is_some() {
        return;
    }
    composer.busy = Some(Busy::Translate);
    let target = composer.target().to_owned();
    ask(s, source, target, None);
}

/// Asks the language model again, this time to keep within the limit.
pub fn shorten(s: &mut State) {
    let composer = slice(s);
    if composer.busy.is_some() {
        return;
    }
    let Some(translation) = composer.translation.as_ref() else { return };
    let source = translation.source.clone();
    composer.busy = Some(Busy::Shorten);
    let target = composer.target().to_owned();
    let prompt = SHORTEN_PROMPT.replace("{maxChars}", &CHATBOX_LIMITS.max_chars.to_string());
    let overrides = TranslationOverrides {
        enabled: None,
        api_type: None,
        key: None,
        endpoint_id: None,
        model: None,
        prompt: Some(prompt),
        reasoning_effort: None,
    };
    ask(s, source, target, Some(overrides));
}

fn ask(s: &mut State, source: String, target: String, overrides: Option<TranslationOverrides>) {
    let input = TranslationTranslateInput {
        text: source.clone(),
        target_language: Some(target),
        overrides,
    };
    s.backend.call(
        "app__translation_translate",
        move |host| async move { request(host.as_ref(), input).await },
        move |s, result, _tx| answered(s, source, result),
    );
}

async fn request(host: &Host, input: TranslationTranslateInput) -> Result<(String, bool), String> {
    let dispatch = host.translate_dispatch(input).await.map_err(|error| error.to_string())?;
    let result = complete_translation(dispatch, &Port(host)).await.map_err(|error| match error {
        TranslationCompletionError::Application(error) => error.to_string(),
        TranslationCompletionError::Port(error) => error,
    })?;
    let llm = serde_json::to_value(result.provider).is_ok_and(|value| value == "openai");
    Ok((result.text, llm))
}

fn answered(s: &mut State, source: String, result: Result<(String, bool), String>) {
    let composer = slice(s);
    composer.busy = None;
    match result {
        // The box may have been edited while this was on its way.
        Ok((text, llm)) if composer.input.text.trim() == source => {
            composer.translation = Some(Translation { source, text, llm });
        }
        Ok(_) => {}
        Err(error) => s.ui.toasts.error(format!(
            "{}: {error}",
            i18n::display("view.tools.chatbox.composer.translation_failed")
        )),
    }
}

pub fn save_phrase(s: &mut State) {
    let phrase = slice(s).input.text.trim().to_owned();
    edit::update(s, |config| {
        let phrases = &mut config.messages.quick_phrases;
        if !phrase.is_empty()
            && !phrases.contains(&phrase)
            && phrases.len() < CHATBOX_LIMITS.max_quick_phrases as usize
        {
            phrases.push(phrase);
        }
    });
}

pub fn remove_phrase(s: &mut State, phrase: &str) {
    edit::update(s, |config| config.messages.quick_phrases.retain(|it| it != phrase));
}

/// Lets the translation command use the assistant for language models.
struct Port<'a>(&'a Host);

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
