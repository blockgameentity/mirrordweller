//! Turns a stored session back into what was on screen.

use super::model::{Message, Status, ToolCall, Transcript};
use super::wire::{StoredMessage, StoredSession};

/// Stored tool rows belong to the reply that follows them; a turn that ended
/// without one (cancelled or failed) still shows them.
fn fold(messages: Vec<StoredMessage>, running: bool) -> Vec<Message> {
    let mut folded: Vec<Message> = Vec::new();
    let mut pending: Option<Message> = None;
    let settle = |mut message: Message| {
        for call in &mut message.tools {
            if call.status == Status::Pending && !running {
                call.status = Status::Error;
            }
        }
        message
    };
    for message in messages {
        match message.role.as_str() {
            "user" => {
                folded.extend(pending.take().map(settle));
                folded.push(Message {
                    id: message.id,
                    user: true,
                    text: message.content,
                    ..Message::default()
                });
            }
            "assistant" => {
                let tools = pending.take().map(|p| p.tools).unwrap_or_default();
                folded.push(settle(Message {
                    id: message.id,
                    text: message.content,
                    tools,
                    ..Message::default()
                }));
            }
            "tool_call" => {
                let Some(call) = message.tool_call else { continue };
                let id = message.id;
                let row = pending.get_or_insert_with(|| Message { id, ..Message::default() });
                row.tools.push(ToolCall {
                    id: call.id,
                    name: call.name,
                    args: call.arguments,
                    ..ToolCall::default()
                });
            }
            "tool_result" => {
                let (Some(result), Some(row)) = (message.tool_result, pending.as_mut()) else {
                    continue;
                };
                if let Some(call) = row.tools.iter_mut().find(|c| c.id == result.tool_call_id) {
                    call.settle(result);
                }
            }
            _ => {}
        }
    }
    folded.extend(pending.map(settle));
    folded
}

/// The transcript of a stored session. Tool rows after the last prompt belong
/// to a running turn, which keeps receiving its events and its waiting card.
pub fn transcript(session: StoredSession) -> Transcript {
    let turn = session.active_turn.filter(|turn| turn.status == "running");
    let mut messages = fold(session.messages, turn.is_some());
    if let (Some(turn), Some(last)) = (turn, messages.last_mut().filter(|m| !m.user)) {
        last.turn_id = turn.turn_id;
        last.streaming = true;
        if let Some(approval) = session.pending_approval {
            if let Some(call) = last.tools.iter_mut().find(|c| c.id == approval.tool_call_id) {
                call.approval = Some(approval);
            }
        }
    }
    Transcript {
        messages,
        entities: session.surfaced_entities,
        panel_open: session.entity_panel_open,
        endpoint_id: session.endpoint_id,
        model: session.model,
        playbook_mode: session.playbook_mode,
        ..Transcript::default()
    }
}
