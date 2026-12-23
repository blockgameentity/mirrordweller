//! A made-up conversation, so an offline snapshot shows the panel in use. It
//! expects the people and places of `demo::fill`. The approval sits on a
//! finished reply so that it shows beside the follow-ups, which a running turn
//! hides.

use chrono::{Duration, Utc};
use serde_json::{json, Value};

use super::chat::{Endpoint, Health, Selection, Summary};
use super::history;
use super::wire::{Approval, StoredSession};
use crate::state::State;

const MIRU: &str = "usr_00000000-0000-4000-8000-000000000000";
const KESTREL: &str = "usr_00000000-0000-4000-8000-000000000001";
const ODA: &str = "usr_00000000-0000-4000-8000-000000000002";
const PUG: &str = "wrld_00000000-0000-4000-8000-000000000001";

const ANSWER: &str = "You spent most of the week with Miru, mostly in The Great Pug.

- Miru joined you on five of the last seven evenings.
- Kestrel was there for the two longest sessions.
- Oda showed up late, usually after 22:00.

| Friend | Time together | Last seen |
| --- | --- | --- |
| Miru | 11.5 h | today |
| Kestrel | 6.2 h | yesterday |
| Oda | 3 h | Friday |

I can add a note on Miru so you remember this.";

fn user(id: &str, name: &str) -> Value {
    json!({ "kind": "user", "id": id, "displayName": name })
}

fn call(id: &str, name: &str, arguments: &str) -> Value {
    json!({ "id": id, "role": "tool_call",
        "toolCall": { "id": id, "name": name, "arguments": arguments } })
}

fn result(id: &str, summary: &str, extra: Value) -> Value {
    let mut outcome = json!({ "toolCallId": id, "ok": true, "summary": summary });
    if let (Some(all), Value::Object(extra)) = (outcome.as_object_mut(), extra) {
        all.extend(extra);
    }
    json!({ "id": format!("{id}-result"), "role": "tool_result", "toolResult": outcome })
}

fn session() -> Value {
    let people = [user(MIRU, "Miru"), user(KESTREL, "Kestrel"), user(ODA, "Oda")];
    let pug = json!({ "kind": "world", "id": PUG, "displayName": "The Great Pug" });
    let points = json!([
        { "key": "Miru", "value": 690 },
        { "key": "Kestrel", "value": 372 },
        { "key": "Oda", "value": 180 },
    ]);
    json!({
        "id": "demo-week",
        "endpointId": "local",
        "model": "qwen3-32b",
        "playbookMode": "auto",
        "entityPanelOpen": false,
        "surfacedEntities": people,
        "messages": [
            { "id": "1", "role": "user", "content": "Who did I spend the most time with this week?" },
            call("c1", "get_top_companions", r#"{"period":"last 7 days"}"#),
            result("c1", "3 companions", json!({
                "entities": [people[0], people[1], people[2], pug],
                "charts": [{ "kind": "topCompanions", "axis": "label", "points": points }],
            })),
            call("c2", "set_friend_note", "{}"),
            { "id": "2", "role": "assistant", "content": ANSWER },
            { "id": "3", "role": "user", "content": "Tell me more about Miru." },
            call("c3", "get_friend_profile", &format!(r#"{{"user":"{MIRU}"}}"#)),
            result("c3", "profile of Miru", json!({ "entities": [people[0]] })),
            { "id": "4", "role": "assistant", "content":
                "Miru's status says **music worlds tonight**, and they are in The Great Pug now." },
        ],
    })
}

/// Fills the panel with a conversation. Whether it is open is the caller's choice.
pub fn demo(s: &mut State) {
    let owner = s.store.me().to_owned();
    let chat = &mut s.features.assistant.chat;
    chat.claim(&owner);
    chat.endpoints = vec![
        Endpoint {
            id: "local".into(),
            name: "Local".into(),
            models: vec!["qwen3-32b".into(), "llama-4-8b".into()],
            ..Endpoint::default()
        },
        Endpoint {
            id: "router".into(),
            name: "OpenRouter".into(),
            models: vec!["anthropic/claude-sonnet".into()],
            ..Endpoint::default()
        },
    ];
    chat.endpoints_loaded = true;
    chat.health = Health::Ok;
    chat.defaults = Selection {
        endpoint_id: Some("local".into()),
        model: Some("qwen3-32b".into()),
        mode: "auto".into(),
    };
    let rows = [
        ("demo-week", "This week's company", true, 0),
        ("demo-worlds", "Worlds I keep going back to", false, 0),
        ("demo-photos", "Screenshots from the rooftop", false, 1),
        ("demo-old", "When did I last see Nim?", false, 12),
    ];
    chat.sessions = rows
        .into_iter()
        .map(|(id, title, pinned, days)| Summary {
            id: id.into(),
            title: title.into(),
            pinned,
            busy: false,
            updated_at: (Utc::now() - Duration::days(days)).to_rfc3339(),
        })
        .collect();
    let Ok(stored) = serde_json::from_value::<StoredSession>(session()) else { return };
    let mut transcript = history::transcript(stored);
    let approval = serde_json::from_value::<Approval>(json!({
        "id": "approval", "toolCallId": "c2",
        "fields": [
            { "name": "userId", "value": "Miru" },
            { "name": "note", "value": "Music world regular. Usually on after 20:00." },
        ],
    }));
    for call in transcript.messages.iter_mut().flat_map(|message| &mut message.tools) {
        if call.id == "c2" {
            call.status = super::model::Status::Pending;
            call.approval = approval.as_ref().ok().cloned();
        }
    }
    chat.transcripts.insert("demo-week".into(), transcript);
    chat.active = Some("demo-week".into());
}
