//! Which endpoint and model answer: loading them, choosing one and checking
//! that it can be reached.

use vrcx_0_assistant::{LlmEndpointDetectModelsInput, PlaybookMode};

use super::actions::call;
use super::chat::{Chat, Endpoint, Health, Selection};
use crate::state::State;

pub const MODES: [&str; 3] = ["auto", "guided", "open"];

fn chat(s: &mut State) -> &mut Chat {
    &mut s.features.assistant.chat
}

/// The serialised name of a playbook mode, both ways.
fn mode_name(mode: &impl serde::Serialize) -> String {
    serde_json::to_value(mode)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn mode_of(name: &str) -> Result<PlaybookMode, serde_json::Error> {
    serde_json::from_value(serde_json::Value::from(name))
}

pub fn load_endpoints(s: &mut State) {
    let scope = chat(s).scope;
    call(
        &s.backend,
        scope,
        "app__llm_endpoint_list",
        |c| c.endpoint_list(),
        |s, result, _tx| {
            chat(s).endpoints_loaded = true;
            match result {
                Ok(endpoints) => {
                    chat(s).endpoints = endpoints
                        .into_iter()
                        .map(|e| Endpoint {
                            id: e.id,
                            name: e.name,
                            base_url: e.base_url,
                            models: e.models,
                            efforts: e
                                .model_reasoning
                                .into_iter()
                                .map(|r| {
                                    let mandatory = r.mandatory;
                                    let efforts = r
                                        .supported_efforts
                                        .into_iter()
                                        .filter(|x| !x.is_empty() && !(mandatory && x == "none"))
                                        .collect();
                                    (r.model_id, efforts)
                                })
                                .collect(),
                        })
                        .collect();
                    probe(s);
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// The choice new chats get, and the reasoning effort.
pub fn load_selection(s: &mut State) {
    let scope = chat(s).scope;
    call(
        &s.backend,
        scope,
        "app__assistant_runtime_status",
        |c| c.runtime_status(),
        |s, result, _tx| match result {
            Ok(status) => {
                let last = status.last_selection;
                chat(s).defaults = Selection {
                    mode: mode_name(&last.playbook_mode),
                    endpoint_id: last.endpoint_id,
                    model: last.model,
                };
                probe(s);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
    call(
        &s.backend,
        scope,
        "app__assistant_reasoning_effort",
        |c| c.assistant_reasoning_effort(),
        |s, result, _tx| {
            if let Ok(effort) = result {
                chat(s).effort = effort;
            }
        },
    );
}

/// Asks the selected endpoint for its models, to colour the status dot.
pub fn probe(s: &mut State) {
    let chat = chat(s);
    let Some(id) = chat.endpoint().filter(|_| chat.has_runtime()).map(|e| e.id.clone()) else {
        chat.health = Health::Unconfigured;
        chat.probed = None;
        return;
    };
    if chat.probed.as_deref() == Some(id.as_str()) {
        return;
    }
    chat.probed = Some(id.clone());
    chat.health = Health::Checking;
    let scope = chat.scope;
    s.backend.call(
        "app__llm_endpoint_detect_models",
        {
            let id = id.clone();
            move |host| async move {
                let controller = host.assistant().await?;
                controller
                    .endpoint_detect_models(LlmEndpointDetectModelsInput {
                        id: Some(id),
                        base_url: None,
                        api_key: None,
                        persist: Some(false),
                    })
                    .await
                    .map_err(|error| error.to_string())
            }
        },
        move |s, result, _tx| {
            let chat = &mut s.features.assistant.chat;
            if chat.scope == scope && chat.probed.as_deref() == Some(id.as_str()) {
                chat.health = if result.is_ok() { Health::Ok } else { Health::Error };
            }
        },
    );
}

/// Applies a choice to the open chat, or to new chats when none is open.
pub fn choose(s: &mut State, next: Selection) {
    let mode = match mode_of(&next.mode) {
        Ok(mode) => mode,
        // Nothing loaded yet means the default mode.
        Err(_) => PlaybookMode::Auto,
    };
    let chat = chat(s);
    let scope = chat.scope;
    let session = chat.active.clone();
    set_local(chat, session.as_deref(), &next);
    probe(s);
    let Selection { endpoint_id, model, .. } = next;
    let failed = |s: &mut State, error: String| {
        s.ui.toasts.error(error);
        s.features.assistant.chat.transcripts.clear();
        load_selection(s);
    };
    match session {
        Some(id) => call(
            &s.backend,
            scope,
            "app__assistant_set_session_runtime",
            move |c| c.set_session_runtime(&id, endpoint_id, model, mode).map(drop),
            move |s, result, _tx| {
                if let Err(error) = result {
                    failed(s, error);
                }
            },
        ),
        None => call(
            &s.backend,
            scope,
            "app__assistant_set_default_runtime",
            move |c| c.set_default_runtime(endpoint_id, model, mode).map(drop),
            move |s, result, _tx| {
                if let Err(error) = result {
                    failed(s, error);
                }
            },
        ),
    }
}

fn set_local(chat: &mut Chat, session: Option<&str>, next: &Selection) {
    match session.and_then(|id| chat.transcripts.get_mut(id)) {
        Some(t) => {
            t.endpoint_id.clone_from(&next.endpoint_id);
            t.model.clone_from(&next.model);
            t.playbook_mode.clone_from(&next.mode);
        }
        None => chat.defaults = next.clone(),
    }
}

pub fn set_effort(s: &mut State, effort: String) {
    let chat = chat(s);
    let previous = std::mem::replace(&mut chat.effort, effort.clone());
    let scope = chat.scope;
    call(
        &s.backend,
        scope,
        "app__assistant_set_reasoning_effort",
        move |c| c.set_assistant_reasoning_effort(&effort),
        move |s, result, _tx| {
            if let Err(error) = result {
                s.features.assistant.chat.effort = previous;
                s.ui.toasts.error(error);
            }
        },
    );
}
