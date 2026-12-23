//! What the sidebar, the composer and the cards do: each one is a call on the
//! assistant controller.

use std::time::Duration;

use rune::{TextEdit, Tx};
use vrcx_0_assistant::{AssistantController, AssistantError};

use super::chat::{Chat, Summary};
use super::wire::StoredSession;
use super::{history, runtime};
use crate::backend::Backend;
use crate::i18n;
use crate::state::State;

/// How long a deleted chat can be brought back.
const UNDO: Duration = Duration::from_secs(5);

/// Runs `work` on the controller and lands it, unless the account changed.
pub fn call<T: Send + 'static>(
    backend: &Backend,
    scope: u64,
    name: &'static str,
    work: impl FnOnce(&AssistantController) -> Result<T, AssistantError> + Send + 'static,
    land: impl FnOnce(&mut State, Result<T, String>, &mut Tx) + Send + 'static,
) {
    backend.call(
        name,
        move |host| async move {
            let controller = host.assistant().await?;
            work(controller).map_err(|error| error.to_string())
        },
        move |s, result, tx| {
            if s.features.assistant.chat.scope == scope {
                land(s, result, tx);
            }
        },
    );
}

fn chat(s: &mut State) -> &mut Chat {
    &mut s.features.assistant.chat
}

/// `call` for the account on screen.
fn ask<T: Send + 'static>(
    s: &State,
    name: &'static str,
    work: impl FnOnce(&AssistantController) -> Result<T, AssistantError> + Send + 'static,
    land: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
) {
    call(&s.backend, s.features.assistant.chat.scope, name, work, |s, result, tx| match result {
        Ok(value) => land(s, value, tx),
        Err(error) => s.ui.toasts.error(error),
    });
}

pub fn refresh_sessions(s: &mut State) {
    ask(
        s,
        "app__assistant_list_sessions",
        |c| Ok(c.list_sessions()),
        |s, sessions, _tx| {
            let chat = chat(s);
            chat.sessions = sessions
                .into_iter()
                .filter(|x| !chat.deleting.contains(&x.id))
                .map(|x| Summary {
                    id: x.id,
                    title: x.title,
                    pinned: x.pinned,
                    busy: x.busy,
                    updated_at: x.updated_at,
                })
                .collect();
        },
    );
}

/// Switches to a chat, reading it from the database the first time. A loaded
/// one is kept current by the events, so it is not read again.
pub fn open_session(s: &mut State, id: &str, tx: &mut Tx) {
    let chat = chat(s);
    if chat.active.as_deref() != Some(id) {
        if let Some(previous) = chat.active.take() {
            if !chat.is_busy(&previous) {
                chat.transcripts.remove(&previous);
            }
        }
        chat.active = Some(id.to_owned());
    }
    chat.draft = None;
    chat.away_from_end = false;
    tx.scroll_to_bottom_instant("assistant-transcript");
    tx.focus("assistant-input", false);
    if chat.transcripts.contains_key(id) {
        runtime::probe(s);
        return;
    }
    load_session(s, id.to_owned());
}

fn load_session(s: &mut State, id: String) {
    let wanted = id.clone();
    ask(
        s,
        "app__assistant_get_session",
        move |c| c.get_session(&wanted),
        move |s, session, _tx| {
            let chat = chat(s);
            if chat.active.as_deref() != Some(id.as_str()) || chat.transcripts.contains_key(&id) {
                return;
            }
            let Some(session) = session else { return };
            match serde_json::to_value(&session)
                .and_then(serde_json::from_value::<StoredSession>)
            {
                Ok(stored) => {
                    if stored.active_turn.as_ref().is_some_and(|t| t.status == "running") {
                        chat.busy.insert(id.clone());
                    }
                    chat.transcripts.insert(id, history::transcript(stored));
                    runtime::probe(s);
                }
                Err(error) => s.ui.toasts.error(error.to_string()),
            }
        },
    );
}

/// Leaves the open chat for an empty one that the first message will create.
pub fn new_chat(s: &mut State, tx: &mut Tx) {
    let chat = chat(s);
    if let Some(previous) = chat.active.take() {
        if !chat.is_busy(&previous) {
            chat.transcripts.remove(&previous);
        }
    }
    chat.draft = None;
    chat.composer = TextEdit::default();
    chat.mentions.clear();
    tx.focus("assistant-input", false);
    runtime::load_selection(s);
}

/// Creates the chat for the first message, then sends it.
fn create_and_send(s: &mut State, text: String) {
    ask(
        s,
        "app__assistant_new_session",
        |c| Ok(c.new_session()),
        move |s, session, _tx| {
            let stored = serde_json::to_value(&session)
                .and_then(serde_json::from_value::<StoredSession>);
            match stored {
                Ok(stored) => {
                    let chat = chat(s);
                    let id = stored.id.clone();
                    chat.transcripts.insert(id.clone(), history::transcript(stored));
                    chat.active = Some(id.clone());
                    post(s, id, text);
                }
                Err(error) => s.ui.toasts.error(error.to_string()),
            }
        },
    );
}

/// Sends `text` to the open chat.
pub fn send(s: &mut State, text: String, tx: &mut Tx) {
    let text = text.trim().to_owned();
    let chat = chat(s);
    if text.is_empty() || !chat.has_runtime() || chat.active_busy() {
        return;
    }
    chat.composer = TextEdit::default();
    chat.mentions.clear();
    chat.draft = None;
    tx.scroll_to_bottom("assistant-transcript");
    match chat.active.clone() {
        Some(id) => post(s, id, text),
        None => create_and_send(s, text),
    }
}

/// Shows the prompt before the host can stream a reply to it.
fn post(s: &mut State, id: String, text: String) {
    let state = chat(s);
    let scope = state.scope;
    if let Some(transcript) = state.transcripts.get_mut(&id) {
        transcript.push_user(&text);
    }
    state.busy.insert(id.clone());
    let locale = Some(i18n::language().to_owned());
    let session = id.clone();
    s.backend.call(
        "app__assistant_send_message",
        move |host| async move {
            let controller = host.assistant().await?;
            controller
                .send_message(Some(session), text, locale)
                .await
                .map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            if s.features.assistant.chat.scope != scope {
                return;
            }
            let Err(error) = result else {
                refresh_sessions(s);
                return;
            };
            let chat = chat(s);
            if let Some(transcript) = chat.transcripts.get_mut(&id) {
                transcript.drop_trailing_user();
            }
            chat.busy.remove(&id);
            if error.contains("assistant endpoint was removed") {
                s.ui.toasts.error(i18n::display("assistant.not_configured"));
                runtime::load_endpoints(s);
            } else {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn stop(s: &mut State) {
    let Some(id) = s.features.assistant.chat.active.clone() else { return };
    ask(
        s,
        "app__assistant_cancel",
        move |c| {
            c.cancel(&id);
            Ok(())
        },
        |_, (), _| {},
    );
}

pub fn answer_approval(s: &mut State, session: String, approval: String, approved: bool) {
    if let Some(transcript) = chat(s).transcripts.get_mut(&session) {
        transcript.resolve_approval(&approval);
    }
    ask(
        s,
        "app__assistant_answer_approval",
        move |c| {
            c.answer_approval(&session, &approval, approved);
            Ok(())
        },
        |_, (), _| {},
    );
}

pub fn answer_choice(s: &mut State, session: String, choice: String, user: Option<String>) {
    let transcript = chat(s).transcripts.get_mut(&session);
    if let Some(found) = transcript.and_then(|t| t.choice_mut(&choice)) {
        found.answer = Some(user.clone());
    }
    ask(
        s,
        "app__assistant_answer_choice",
        move |c| {
            c.answer_choice(&session, &choice, user);
            Ok(())
        },
        |_, (), _| {},
    );
}

pub fn set_panel_open(s: &mut State, open: bool) {
    let chat = chat(s);
    let Some(id) = chat.active.clone() else { return };
    if let Some(transcript) = chat.transcripts.get_mut(&id) {
        transcript.panel_open = open;
    }
    ask(
        s,
        "app__assistant_set_panel_open",
        move |c| {
            c.set_entity_panel_open(&id, open);
            Ok(())
        },
        |_, (), _| {},
    );
}

pub fn set_pinned(s: &mut State, id: String, pinned: bool) {
    if let Some(session) = chat(s).sessions.iter_mut().find(|x| x.id == id) {
        session.pinned = pinned;
    }
    ask(
        s,
        "app__assistant_set_session_pinned",
        move |c| c.set_session_pinned(&id, pinned),
        |s, (), _| refresh_sessions(s),
    );
}

pub fn commit_rename(s: &mut State) {
    let Some((id, edit)) = chat(s).renaming.take() else { return };
    let title = edit.text.trim().to_owned();
    let Some(session) = chat(s).sessions.iter_mut().find(|x| x.id == id) else { return };
    if title.is_empty() || title == session.title {
        return;
    }
    session.title.clone_from(&title);
    ask(
        s,
        "app__assistant_rename_session",
        move |c| c.rename_session(&id, &title),
        |s, (), _| refresh_sessions(s),
    );
}

/// Takes the chat off the list and deletes it once the chance to undo is over.
pub fn delete(s: &mut State, id: String) {
    let chat = chat(s);
    chat.sessions.retain(|session| session.id != id);
    chat.transcripts.remove(&id);
    chat.busy.remove(&id);
    if chat.active.as_deref() == Some(id.as_str()) {
        chat.active = None;
    }
    chat.deleting.push(id.clone());
    let scope = chat.scope;
    let undone = id.clone();
    s.ui.toasts.action(
        i18n::display("assistant.session_deleted"),
        i18n::display("assistant.undo"),
        UNDO,
        move |s, _tx| {
            if s.features.assistant.chat.scope == scope {
                undo_delete(s, &undone);
            }
        },
    );
    s.backend.call(
        "assistant_delete_wait",
        move |_host| async move {
            tokio::time::sleep(UNDO).await;
            Ok::<_, String>(())
        },
        move |s, _result, _tx| {
            if s.features.assistant.chat.scope == scope {
                commit_delete(s, id);
            }
        },
    );
}

fn commit_delete(s: &mut State, id: String) {
    if !chat(s).deleting.contains(&id) {
        return;
    }
    let gone = id.clone();
    ask(
        s,
        "app__assistant_delete_session",
        move |c| {
            c.delete_session(&gone);
            Ok(())
        },
        move |s, (), _tx| {
            chat(s).deleting.retain(|x| *x != id);
            refresh_sessions(s);
        },
    );
}

fn undo_delete(s: &mut State, id: &str) {
    chat(s).deleting.retain(|x| x != id);
    refresh_sessions(s);
}
