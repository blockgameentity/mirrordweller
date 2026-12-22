//! One turn of the conversation: the prompt, or the reply with its steps,
//! questions, text, pictures and charts.

use rune::{El, Tx, col, icon, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Markdown, Spinner,
};

use super::model::{Message, Status, ToolCall};
use super::wire::Entity;
use super::{actions, cards, charts, links, shots};
use crate::assistant::{parse_entity_href, split_mentions, EntityKind, Segment};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// An entity link opens the dock; a web address opens the browser.
fn follow(s: &mut State, url: &str, tx: &mut Tx) {
    if let Some((kind, id)) = parse_entity_href(url) {
        let kind = match kind {
            EntityKind::User => Kind::User,
            EntityKind::World => Kind::World,
        };
        let name = name_of(s, &id);
        crate::shell::inspect(s, kind, &id, &name, tx);
    } else if url.starts_with("http://") || url.starts_with("https://") {
        if let Err(error) = tx.open_url(url) {
            s.ui.toasts.error(error.to_string());
        }
    }
}

/// The best name known for an id, for the dock's title.
fn name_of(s: &State, id: &str) -> String {
    let friend = s.store.roster.friends.get(id).map(|f| f.name.clone());
    friend
        .or_else(|| {
            let transcript = s.features.assistant.chat.transcript()?;
            let named = |e: &Entity| (e.id == id).then(|| e.display_name.clone());
            transcript.entities.iter().find_map(named).or_else(|| {
                transcript.messages.iter().flat_map(Message::entities).find_map(|e| named(&e))
            })
        })
        .unwrap_or_default()
}

/// What a friend is doing, shown when the pointer rests on their name.
fn hover_lines(s: &State) -> Vec<(String, String)> {
    s.store
        .roster
        .friends
        .values()
        .filter(|f| f.online())
        .map(|f| {
            let status = if f.status_text.is_empty() { &f.status } else { &f.status_text };
            (f.id.clone(), format!("{}: {status}", f.name))
        })
        .collect()
}

fn markdown(s: &State, k: &Kit, source: String, streaming: bool, breaks: bool) -> El {
    let friends = hover_lines(s);
    Markdown::new(source)
        .streaming(streaming)
        .hard_breaks(breaks)
        .selectable(true)
        .link_help(move |url| {
            let (_, id) = parse_entity_href(url)?;
            friends.iter().find(|(known, _)| *known == id).map(|(_, line)| line.clone())
        })
        .on_link_tx(follow)
        .build(k)
}

/// A prompt as Markdown: its own characters kept literally, mentions as links.
fn prompt_source(body: &str) -> String {
    split_mentions(body)
        .into_iter()
        .map(|segment| match segment {
            Segment::Text(text) => links::escape(&text),
            Segment::Mention { kind, id, name } => links::link(&format!("@{name}"), kind, &id),
        })
        .collect()
}

/// A prompt as it is copied, mentions by name.
pub fn plain(body: &str) -> String {
    split_mentions(body)
        .into_iter()
        .map(|segment| match segment {
            Segment::Text(text) => text,
            Segment::Mention { name, .. } => format!("@{name}"),
        })
        .collect()
}

fn step(k: &Kit, call: &ToolCall) -> El {
    let action = cards::named("assistant.tools", &call.name);
    let (mark, color, action) = match call.status {
        Status::Pending => (None, k.c.text_muted, action),
        Status::Done => (Some(&icons::CHECK), k.c.text_muted, action),
        Status::Error => (Some(&icons::X), k.c.danger.fg, action),
        Status::Denied => (
            Some(&icons::BAN),
            k.c.text_muted,
            i18n::display_with("assistant.approval.declined", &[("action", &action)]),
        ),
    };
    let mark = match mark {
        Some(picture) => icon(picture, 12.0).color(color),
        None => Spinner::new().build(k),
    };
    let mut line = row()
        .key(format!("step-{}", call.id))
        .w_full()
        .pl(20.0)
        .gap(6.0)
        .items_center()
        .child(mark)
        .child(text(action).font(k.ty.small).color(color).truncate());
    if !call.summary.is_empty() {
        line = line.help(call.summary.clone());
    }
    line
}

/// The tool calls, folded to one line.
fn trace(s: &State, k: &Kit, message: &Message) -> Option<El> {
    let running = message.streaming
        && (message.text.trim().is_empty()
            || message.tools.iter().any(|call| call.status == Status::Pending));
    if message.tools.is_empty() {
        return running.then(|| waiting(k, "assistant.thinking"));
    }
    let open = s.features.assistant.chat.unfolded.contains(&message.id);
    let id = message.id.clone();
    let title = i18n::display(if running {
        "assistant.trace.working"
    } else {
        "assistant.trace.done"
    });
    let mark = if running {
        Spinner::new().build(k)
    } else {
        icon(&icons::SPARKLES, 13.0).color(k.c.icon_faint)
    };
    let fold = if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let head = row()
        .key("trace-head")
        .role("button")
        .label(title.clone())
        .focusable(true)
        .gap(6.0)
        .items_center()
        .self_start()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| {
            let unfolded = &mut s.features.assistant.chat.unfolded;
            if !unfolded.remove(&id) {
                unfolded.insert(id.clone());
            }
        })
        .child(mark)
        .child(text(title).font(k.ty.small).color(k.c.text_muted))
        .child(icon(fold, 12.0).color(k.c.icon_faint));
    let mut all = col().w_full().gap(4.0).child(head);
    if open {
        all = all.children(message.tools.iter().map(|call| step(k, call)));
    }
    Some(all)
}

pub fn waiting(k: &Kit, key: &str) -> El {
    row()
        .key("waiting")
        .role("status")
        .gap(6.0)
        .items_center()
        .child(Spinner::new().build(k))
        .child(text(i18n::display(key)).font(k.ty.small).color(k.c.text_muted))
}

fn copy_button(k: &Kit, body: String) -> El {
    let label = i18n::t("ui.assistant.copy", "Copy");
    IconButton::new(&icons::COPY)
        .label(label.clone())
        .help(label)
        .variant(IconButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press_tx(move |s: &mut State, tx| {
            tx.copy(body.clone());
            s.ui.toasts.success(i18n::t("ui.assistant.copied", "Copied"));
        })
        .build(k)
        .key("copy")
}

fn prompt(k: &Kit, s: &State, message: &Message) -> El {
    col()
        .key(format!("message-{}", message.id))
        .w_full()
        .gap(2.0)
        .items_end()
        .child(
            col()
                .max_w(520.0)
                .px(12.0)
                .py(8.0)
                .radius(12.0)
                .fill(k.c.surface_raised)
                .child(markdown(s, k, prompt_source(&message.text), false, true)),
        )
        .child(copy_button(k, plain(&message.text)))
}

/// `retry` is the prompt to send again when this reply is the failed last one.
pub fn build(s: &State, k: &Kit, session: &str, message: &Message, retry: Option<String>) -> El {
    if message.user {
        return prompt(k, s, message);
    }
    let mut body = col().key(format!("message-{}", message.id)).w_full().gap(8.0);
    body = body.children(trace(s, k, message));
    for call in &message.tools {
        if let Some(approval) = &call.approval {
            body = body.child(cards::approval(k, session, &call.name, approval));
        }
    }
    for choice in &message.choices {
        body = body.child(cards::choice(k, session, choice, message.streaming));
    }
    let written = !message.text.trim().is_empty();
    if written {
        let source = links::linkify(&message.text, &message.entities());
        body = body.child(markdown(s, k, source, message.streaming, false).key("text"));
        if message.streaming {
            body = body.child(text("…").font(k.ty.ui).color(k.c.text_muted).key("writing"));
        }
    }
    if !message.streaming {
        if let Some(found) = message.tools.iter().rev().find_map(|c| c.screenshots.as_ref()) {
            body = body.child(shots::strip(s, k, found));
        }
        body = body.children(charts::build(s, k, message));
    }
    if let Some(error) = &message.error {
        let mut failed = col()
            .key("error")
            .w_full()
            .padding(10.0)
            .gap(6.0)
            .radius(8.0)
            .fill(k.c.danger.bg)
            .border(1.0, k.c.danger.border)
            .child(text(error.clone()).font(k.ty.ui).color(k.c.danger.fg).wrap());
        if let Some(prompt) = retry {
            failed = failed.child(
                Button::new(i18n::t("ui.assistant.retry", "Try again"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .icon(&icons::ROTATE_CCW)
                    .on_press_tx(move |s: &mut State, tx| actions::send(s, prompt.clone(), tx))
                    .build(k)
                    .key("retry")
                    .self_start(),
            );
        }
        body = body.child(failed);
    }
    if written && !message.streaming {
        body = body.child(copy_button(k, message.text.clone()).self_start());
    }
    body
}
