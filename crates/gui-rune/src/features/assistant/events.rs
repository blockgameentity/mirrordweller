//! Live events from a running turn.

use serde::Deserialize;

use super::chat::Chat;
use super::model::{Choice, ToolCall};
use super::telemetry;
use super::wire::{Approval, Candidate, Entity, ToolOutcome};
use crate::backend::events::Event;
use crate::state::State;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Envelope {
    owner_user_id: String,
    session_id: String,
    turn_id: String,
    text: String,
    replace: bool,
    tool_call_id: String,
    name: String,
    args: String,
    message: String,
    code: String,
    choice_id: String,
    query: String,
    candidates: Vec<Candidate>,
    approval: Approval,
    entities: Vec<Entity>,
}

pub fn on_event(s: &mut State, event: &Event) {
    let owner = s.store.me().to_owned();
    s.features.assistant.chat.claim(&owner);
    if !event.name.starts_with("assistant") {
        return;
    }
    let Some(envelope) = event.decode::<Envelope>() else { return };
    if envelope.owner_user_id.is_empty() || envelope.owner_user_id != owner {
        return;
    }
    let outcome = match event.name.as_str() {
        "assistantToolResult" => event.decode::<ToolOutcome>(),
        _ => None,
    };
    report(s, &event.name, &envelope, outcome.as_ref());
    apply(&mut s.features.assistant.chat, &event.name, envelope, outcome);
}

fn apply(chat: &mut Chat, name: &str, event: Envelope, outcome: Option<ToolOutcome>) {
    let id = event.session_id.clone();
    if matches!(name, "assistantDone" | "assistantError") {
        chat.busy.remove(&id);
        for session in chat.sessions.iter_mut().filter(|session| session.id == id) {
            session.busy = false;
        }
    }
    // A chat that is not loaded is read from the database when it is opened.
    let Some(transcript) = chat.transcripts.get_mut(&id) else { return };
    let turn = event.turn_id.as_str();
    match name {
        "assistantDelta" => transcript.delta(turn, &event.text, event.replace),
        "assistantToolCall" => transcript.reply(turn).tools.push(ToolCall {
            id: event.tool_call_id,
            name: event.name,
            args: event.args,
            ..ToolCall::default()
        }),
        "assistantToolResult" => {
            let Some(outcome) = outcome else { return };
            let reply = transcript.reply(turn);
            if let Some(call) = reply.tools.iter_mut().find(|c| c.id == outcome.tool_call_id) {
                call.settle(outcome);
            }
        }
        "assistantChoiceRequest" => transcript.reply(turn).choices.push(Choice {
            id: event.choice_id,
            query: event.query,
            candidates: event.candidates,
            ..Choice::default()
        }),
        "assistantApprovalRequest" => {
            let approval = event.approval;
            let reply = transcript.reply(turn);
            if let Some(call) = reply.tools.iter_mut().find(|c| c.id == approval.tool_call_id) {
                call.approval = Some(approval);
            }
        }
        "assistantTurnEntities" => transcript.surface(event.entities),
        "assistantDone" => transcript.done(turn),
        "assistantError" => transcript.fail(turn, &event.message),
        _ => {}
    }
}

fn report(s: &mut State, name: &str, event: &Envelope, outcome: Option<&ToolOutcome>) {
    let calls = &mut s.features.assistant.chat.calls;
    match name {
        "assistantToolCall" => {
            calls.insert(event.tool_call_id.clone(), (event.name.clone(), event.args.clone()));
        }
        "assistantToolResult" => {
            let Some(outcome) = outcome else { return };
            let (source, args) = calls.remove(&outcome.tool_call_id).unwrap_or_default();
            if !outcome.ok && !outcome.denied {
                telemetry::tool_error(&s.backend, &source, &args, &outcome.summary);
            }
        }
        "assistantError" => telemetry::turn_error(&s.backend, &event.code, &event.message),
        _ => {}
    }
}
