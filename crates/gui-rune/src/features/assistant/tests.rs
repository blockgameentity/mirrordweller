//! Behaviour of the panel.

use rune::{Env, Runtime};
use serde_json::json;

use super::chat::{Chat, Endpoint, Selection};
use super::wire::{Entity, StoredSession};
use super::{history, links, message};
use crate::backend::events::Event;
use crate::state::State;

fn stored(value: serde_json::Value) -> StoredSession {
    serde_json::from_value(value).expect("a session")
}

fn signed_in() -> State {
    let mut s = State::default();
    s.signed_in = true;
    s.store.session =
        Some(crate::store::Session { user_id: "usr_me".into(), ..Default::default() });
    s.features.assistant.chat.claim("usr_me");
    s
}

/// A chat with a model, one stored prompt and a turn still running.
fn with_chat() -> State {
    let mut s = signed_in();
    s.assistant.open = true;
    let chat = &mut s.features.assistant.chat;
    chat.endpoints = vec![Endpoint {
        id: "local".into(),
        name: "Local".into(),
        models: vec!["small".into()],
        ..Endpoint::default()
    }];
    chat.endpoints_loaded = true;
    chat.defaults =
        Selection { endpoint_id: Some("local".into()), model: Some("small".into()), mode: "auto".into() };
    let mut transcript = history::transcript(stored(json!({
        "id": "one",
        "messages": [{ "id": "m1", "role": "user", "content": "Who was that?" }],
        "endpointId": "local",
        "model": "small",
    })));
    transcript.reply("turn");
    chat.transcripts.insert("one".into(), transcript);
    chat.active = Some("one".into());
    chat.busy.insert("one".into());
    s
}

fn event(s: &mut State, name: &str, mut payload: serde_json::Value) {
    payload["ownerUserId"] = json!("usr_me");
    payload["sessionId"] = json!("one");
    payload["turnId"] = json!("turn");
    super::events::on_event(s, &Event { name: name.to_owned(), payload });
}

#[test]
fn a_streamed_reply_grows_and_the_final_text_replaces_it() {
    let mut s = with_chat();
    event(&mut s, "assistantDelta", json!({ "text": "Ali" }));
    event(&mut s, "assistantDelta", json!({ "text": "ce" }));
    let reply = |s: &State| s.features.assistant.chat.transcript().unwrap().messages[1].clone();
    assert_eq!(reply(&s).text, "Alice");
    event(&mut s, "assistantDelta", json!({ "text": "It was Alice.", "replace": true }));
    event(&mut s, "assistantDone", json!({}));
    assert_eq!(reply(&s).text, "It was Alice.");
    assert!(!reply(&s).streaming);
    assert!(!s.features.assistant.chat.active_busy());
}

#[test]
fn another_accounts_events_are_ignored() {
    let mut s = with_chat();
    let payload = json!({
        "ownerUserId": "usr_other", "sessionId": "one", "turnId": "turn", "text": "secret"
    });
    let event = Event { name: "assistantDelta".into(), payload };
    super::events::on_event(&mut s, &event);
    assert_eq!(s.features.assistant.chat.transcript().unwrap().messages[1].text, "");
}

#[test]
fn an_approval_card_waits_on_its_tool_call_and_a_failure_offers_the_prompt_again() {
    let mut s = with_chat();
    event(&mut s, "assistantToolCall", json!({ "toolCallId": "c1", "name": "set_friend_note" }));
    event(&mut s, "assistantApprovalRequest", json!({
        "approval": { "id": "a1", "toolCallId": "c1", "fields": [{ "name": "note", "value": "hi" }] }
    }));
    let waiting = |s: &State| {
        s.features.assistant.chat.transcript().unwrap().messages[1].tools[0].approval.is_some()
    };
    assert!(waiting(&s));
    event(&mut s, "assistantError", json!({ "message": "the model stopped" }));
    assert!(!waiting(&s));
    let transcript = s.features.assistant.chat.transcript().unwrap();
    assert_eq!(transcript.retry_prompt().as_deref(), Some("Who was that?"));
}

#[test]
fn stored_tool_rows_fold_into_the_reply_that_follows_them() {
    let transcript = history::transcript(stored(json!({
        "messages": [
            { "id": "1", "role": "user", "content": "hi" },
            { "id": "2", "role": "tool_call",
              "toolCall": { "id": "c", "name": "find_user", "arguments": "{}" } },
            { "id": "3", "role": "tool_result",
              "toolResult": { "toolCallId": "c", "ok": false, "denied": true } },
            { "id": "4", "role": "assistant", "content": "done" },
            { "id": "5", "role": "tool_call",
              "toolCall": { "id": "d", "name": "find_user", "arguments": "{}" } },
        ]
    })));
    assert_eq!(transcript.messages.len(), 3);
    assert_eq!(transcript.messages[1].tools[0].status, super::model::Status::Denied);
    // A turn that ended without a reply still shows its call, as failed.
    assert_eq!(transcript.messages[2].tools[0].status, super::model::Status::Error);
}

#[test]
fn only_whole_names_outside_code_and_links_become_links() {
    let entities =
        [Entity { kind: "user".into(), id: "usr_a".into(), display_name: "Ann".into() }];
    let linked = links::linkify("Ann, Annie, `Ann` and [Ann](x)", &entities);
    assert_eq!(linked, "[Ann](vrcx-0://user/open?id=usr_a), Annie, `Ann` and [Ann](x)");
}

#[test]
fn a_prompt_is_copied_with_mentions_by_name() {
    let body = "How is [@Ann](vrcx-0://user/open?id=usr_a)?";
    assert_eq!(message::plain(body), "How is @Ann?");
}

#[test]
fn changing_account_forgets_the_chats() {
    let mut chat = Chat::default();
    chat.claim("usr_a");
    chat.active = Some("one".into());
    let scope = chat.scope;
    chat.claim("usr_b");
    assert_eq!(chat.active, None);
    assert_ne!(chat.scope, scope);
}

#[test]
fn opening_the_panel_loads_it_and_the_close_button_closes_it() {
    let mut s = signed_in();
    s.assistant.open = true;
    let size = (1280.0, 800.0);
    let view = |s: &State, _cx: &mut rune::Cx<State>| crate::shell::view(s, _cx);
    let mut rt = Runtime::new(s, view, size, Env::new(true, 1.0));
    rt.frame(0.0);
    let calls = rt.state.backend.calls();
    for wanted in
        ["app__assistant_list_sessions", "app__llm_endpoint_list", "app__assistant_runtime_status"]
    {
        assert!(calls.contains(&wanted), "{wanted} in {calls:?}");
    }
    let (x, y) = rt.find("assistant-close").expect("a close button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(!rt.state.assistant.open);
}


#[test]
fn sending_from_a_small_window_reaches_the_open_chat() {
    let view = |s: &State, cx: &mut rune::Cx<State>| crate::shell::view(s, cx);
    let mut rt = Runtime::new(with_chat(), view, (880.0, 560.0), Env::new(true, 1.0));
    rt.frame(0.0);
    // The turn that was running when the panel opened has ended.
    rt.state.features.assistant.chat.busy.clear();
    rt.state.features.assistant.chat.composer = rune::TextEdit::new("Hello".to_owned());
    rt.frame(0.0);
    let (x, y) = rt.find("assistant-send").expect("a send button");
    assert!(x < 880.0 && y < 560.0, "on screen: {x} {y}");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.backend.calls().contains(&"app__assistant_send_message"));
    let messages = &rt.state.features.assistant.chat.transcript().expect("the chat").messages;
    assert_eq!(messages.last().map(|m| m.text.as_str()), Some("Hello"));
}

#[test]
fn a_failed_tool_call_is_reported_without_what_was_typed() {
    let args = r#"{"sort":"name","query":"Alice","period":"last 3 weeks with bob"}"#;
    assert_eq!(
        super::telemetry::tool_summary(args, "Invalid argument").as_deref(),
        Some("period=last 3 weeks <word> <word>, query=<text>, sort=name; result=invalid_args"),
    );
    assert_eq!(super::telemetry::tool_summary("", "").as_deref(), None);

    let mut s = with_chat();
    event(&mut s, "assistantToolCall", json!({ "toolCallId": "c1", "name": "find_user" }));
    event(&mut s, "assistantToolResult", json!({ "toolCallId": "c1", "ok": false }));
    assert!(s.backend.calls().contains(&"app__telemetry_record_events"));
}
