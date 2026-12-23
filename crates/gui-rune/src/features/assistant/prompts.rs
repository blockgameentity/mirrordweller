//! Ready-made questions: the examples, the ones about a person, a world or the
//! screenshots, and the follow-ups under a profile.

use rune::{TextEdit, Tx, col, row, text, El};
use rune_kit::Kit;
use serde_json::Value;

use super::actions;
use super::chat::Mention;
use super::model::{Message, Status};
use super::wire::Entity;
use crate::assistant::{mention_token, EntityKind};
use crate::i18n;
use crate::state::State;

/// What the composer was opened about.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub screenshots: bool,
    pub target: Option<Mention>,
}

/// A question: what the button reads and what is sent.
pub struct Prompt {
    pub label: String,
    pub text: String,
}

const LIMIT: usize = 4;

/// Opens the panel on a fresh chat about `draft`.
pub fn start(s: &mut State, draft: Draft, tx: &mut Tx) {
    let owner = s.store.me().to_owned();
    s.features.assistant.chat.claim(&owner);
    s.assistant.open = true;
    actions::new_chat(s, tx);
    let chat = &mut s.features.assistant.chat;
    if let Some(target) = &draft.target {
        chat.composer = TextEdit::new(format!("@{} ", target.name));
        chat.mentions = vec![target.clone()];
    }
    chat.draft = Some(draft);
}

fn keys(screenshots: bool, kind: Option<&str>, friend: bool) -> &'static [&'static str] {
    match (screenshots, kind) {
        (true, None) => &[
            "assistant.screenshots.top_people",
            "assistant.screenshots.top_worlds",
            "assistant.screenshots.latest_together",
            "assistant.screenshots.monthly",
        ],
        (true, Some("world")) => {
            &["assistant.screenshots.world_people", "assistant.screenshots.world_count"]
        }
        (true, Some(_)) => &[
            "assistant.screenshots.person_latest",
            "assistant.screenshots.person_first",
            "assistant.screenshots.person_worlds",
        ],
        (false, Some("world")) => &[
            "assistant.brief.world",
            "assistant.follow_up.world_visits",
            "assistant.follow_up.world_people",
            "assistant.follow_up.world_popularity",
        ],
        (false, _) if friend => &[
            "assistant.brief.prompt",
            "assistant.follow_up.companions",
            "assistant.follow_up.mutuals",
            "assistant.follow_up.fading",
            "assistant.follow_up.last_visit",
        ],
        (false, _) => &[
            "assistant.brief.prompt",
            "assistant.follow_up.last_visit",
            "assistant.follow_up.companions",
            "assistant.follow_up.mutuals",
        ],
    }
}

fn token(mention: &Mention) -> String {
    let kind = EntityKind::parse(mention.kind).unwrap_or(EntityKind::User);
    mention_token(kind, &mention.id, &mention.name)
}

fn build(s: &State, screenshots: bool, target: Option<&Mention>, brief: bool) -> Vec<Prompt> {
    let friend = target.is_some_and(|t| s.store.roster.friends.contains_key(&t.id));
    keys(screenshots, target.map(|t| t.kind), friend)
        .iter()
        .filter(|key| brief || !key.starts_with("assistant.brief."))
        .take(LIMIT)
        .map(|key| {
            let name = target.map_or("", |t| t.name.as_str());
            let mention = target.map(token).unwrap_or_default();
            Prompt {
                label: i18n::display_with(key, &[("mention", name)]),
                text: i18n::display_with(key, &[("mention", &mention)]),
            }
        })
        .collect()
}

/// The questions offered above the composer of an empty chat.
pub fn suggestions(s: &State) -> Vec<Prompt> {
    match &s.features.assistant.chat.draft {
        Some(draft) if !draft.screenshots && draft.target.is_none() => Vec::new(),
        Some(draft) => build(s, draft.screenshots, draft.target.as_ref(), true),
        None => ["assistant.example_1", "assistant.example_2", "assistant.example_3"]
            .iter()
            .map(|key| {
                let label = i18n::display(key);
                Prompt { text: label.clone(), label }
            })
            .collect(),
    }
}

/// Who or what a finished reply looked up a profile of.
fn subject(message: &Message) -> Option<Mention> {
    if message.user || message.streaming {
        return None;
    }
    let call = message.tools.iter().rev().find(|c| {
        c.status == Status::Done
            && matches!(c.name.as_str(), "get_friend_profile" | "get_world_profile")
    })?;
    let kind = if call.name == "get_friend_profile" { "user" } else { "world" };
    let args: Value = serde_json::from_str(&call.args).ok()?;
    let requested = args.get(kind).and_then(Value::as_str).unwrap_or_default();
    let found: Vec<&Entity> = call.entities.iter().filter(|e| e.kind == kind).collect();
    let entity = found
        .iter()
        .find(|e| e.id == requested)
        .or_else(|| found.iter().find(|e| e.display_name == requested))
        .or_else(|| found.first().filter(|_| kind == "world" && found.len() == 1))?;
    (!entity.display_name.is_empty()).then(|| Mention {
        name: entity.display_name.clone(),
        kind,
        id: entity.id.clone(),
    })
}

/// The follow-ups under the last reply, if it was about someone or somewhere.
pub fn follow_ups(s: &State) -> Vec<Prompt> {
    let chat = &s.features.assistant.chat;
    if chat.active_busy() {
        return Vec::new();
    }
    let target = chat.transcript().and_then(|t| t.messages.last()).and_then(subject);
    target.map_or_else(Vec::new, |target| build(s, false, Some(&target), false))
}

/// The numbered list of follow-ups; the number keys pick them too.
pub fn follow_up_list(k: &Kit, prompts: Vec<Prompt>) -> El {
    let mut list = col()
        .key("follow-ups")
        .w_full()
        .gap(2.0)
        .pt(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_muted)
        .child(
            text(i18n::display("assistant.follow_up.title"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .px(8.0),
        );
    for (index, prompt) in prompts.into_iter().enumerate() {
        let send = prompt.text;
        list = list.child(
            row()
                .key(format!("follow-up-{index}"))
                .role("button")
                .label(prompt.label.clone())
                .focusable(true)
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(8.0)
                .items_center()
                .radius(6.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| actions::send(s, send.clone(), tx))
                .child(
                    text((index + 1).to_string()).font(k.ty.small).color(k.c.text_faint).w(14.0),
                )
                .child(text(prompt.label).font(k.ty.ui).color(k.c.text_base).wrap().grow(1.0).w(0.0)),
        );
    }
    list
}
