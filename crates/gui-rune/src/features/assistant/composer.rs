//! The message box, its `@` list and the line under it.

use rune::{El, Key, KeyEvent, TextEdit, Tx, col, row, text};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextArea,
};

use super::chat::{Chat, Mention};
use super::{actions, prompts, toolbar};
use crate::assistant::{encode_mentions, find_mention_query, EntityKind};
use crate::i18n;
use crate::state::State;
use crate::store::Friend;
use crate::ui::{self, icons};

const CANDIDATES: usize = 8;

/// The `@word` at the caret whose list should show.
fn query(chat: &Chat) -> Option<(usize, String)> {
    let edit = &chat.composer;
    find_mention_query(&edit.text, edit.focus)
        .filter(|(start, _)| chat.mention_dismissed != Some(*start))
}

/// Friends matching it, names that start with it first.
fn candidates(s: &State) -> Vec<&Friend> {
    let Some((_, query)) = query(&s.features.assistant.chat) else { return Vec::new() };
    let query = query.to_lowercase();
    let (mut starting, containing): (Vec<&Friend>, Vec<&Friend>) = s
        .store
        .roster
        .by_name()
        .into_iter()
        .filter(|f| f.name.to_lowercase().contains(&query))
        .partition(|f| f.name.to_lowercase().starts_with(&query));
    starting.extend(containing);
    starting.truncate(CANDIDATES);
    starting
}

fn pick(s: &mut State, id: &str) {
    let Some(name) = s.store.roster.friends.get(id).map(|f| f.name.clone()) else { return };
    let chat = &mut s.features.assistant.chat;
    let Some((start, query)) = query(chat) else { return };
    let mut body = chat.composer.text.clone();
    body.replace_range(start..start + 1 + query.len(), &format!("@{name} "));
    let caret = start + name.len() + 2;
    chat.composer = TextEdit::new(body);
    chat.composer.focused = true;
    chat.composer.anchor = caret;
    chat.composer.focus = caret;
    chat.mentions.retain(|m| m.name != name);
    chat.mentions.push(Mention { name, kind: "user", id: id.to_owned() });
    chat.mention_index = 0;
}

/// Types an `@` at the caret, which opens the list.
fn start_mention(s: &mut State, tx: &mut Tx) {
    let chat = &mut s.features.assistant.chat;
    let mut body = chat.composer.text.clone();
    let mut caret = chat.composer.focus.min(body.len());
    if body[..caret].chars().next_back().is_some_and(|c| !c.is_whitespace()) {
        body.insert(caret, ' ');
        caret += 1;
    }
    body.insert(caret, '@');
    caret += 1;
    chat.composer = TextEdit::new(body);
    chat.composer.focused = true;
    chat.composer.anchor = caret;
    chat.composer.focus = caret;
    chat.mention_dismissed = None;
    chat.mention_index = 0;
    tx.focus("assistant-input", false);
}

pub fn submit(s: &mut State, tx: &mut Tx) {
    let chat = &s.features.assistant.chat;
    let mentions: Vec<(String, EntityKind, String)> = chat
        .mentions
        .iter()
        .filter_map(|m| Some((m.name.clone(), EntityKind::parse(m.kind)?, m.id.clone())))
        .collect();
    let body = encode_mentions(chat.composer.text.trim(), &mentions);
    actions::send(s, body, tx);
}

/// Keys the box takes before it types: the `@` list's, sending and the number
/// keys of the follow-ups.
fn key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let shown: Vec<String> = candidates(s).iter().map(|f| f.id.clone()).collect();
    if !shown.is_empty() {
        let chat = &mut s.features.assistant.chat;
        let at = chat.mention_index.min(shown.len() - 1);
        match event.key {
            Key::Down => chat.mention_index = (at + 1) % shown.len(),
            Key::Up => chat.mention_index = (at + shown.len() - 1) % shown.len(),
            Key::Enter | Key::Tab => pick(s, &shown[at]),
            Key::Escape => chat.mention_dismissed = query(chat).map(|(start, _)| start),
            _ => return false,
        }
        return true;
    }
    if event.key == Key::Enter && !event.mods.shift {
        submit(s, tx);
        return true;
    }
    if let Key::Text(typed) = &event.key {
        let chosen = typed.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
        let plain = !event.mods.alt && !event.mods.cmd;
        if plain && s.features.assistant.chat.composer.text.is_empty() {
            let mut offered = prompts::follow_ups(s);
            if let Some(index) = chosen.filter(|index| *index < offered.len()) {
                actions::send(s, offered.swap_remove(index).text, tx);
                return true;
            }
        }
    }
    false
}

fn mention_list(s: &State, k: &Kit) -> Option<El> {
    let found = candidates(s);
    if found.is_empty() {
        return None;
    }
    let at = s.features.assistant.chat.mention_index.min(found.len() - 1);
    let mut list = col()
        .key("mention-list")
        .role("listbox")
        .label(i18n::display("assistant.mention.list"))
        .w(280.0)
        .padding(4.0)
        .radius(10.0)
        .fill(k.c.surface_raised)
        .border(1.0, k.c.border_muted);
    for (index, friend) in found.into_iter().enumerate() {
        let id = friend.id.clone();
        let mut line = row()
            .key(format!("mention-{id}"))
            .role("option")
            .label(friend.name.clone())
            .w_full()
            .h(34.0)
            .px(6.0)
            .gap(8.0)
            .items_center()
            .radius(6.0)
            .hover_fill(k.c.hover)
            .on_press(move |s: &mut State| pick(s, &id))
            .child(ui::avatar(s, k, friend, 22.0))
            .child(text(friend.name.clone()).font(k.ty.ui).color(k.c.text_base).truncate());
        if index == at {
            line = line.fill(k.c.hover);
        }
        list = list.child(line);
    }
    Some(list)
}

fn suggestion_row(s: &State, k: &Kit) -> Option<El> {
    let chat = &s.features.assistant.chat;
    let empty = chat.transcript().is_none_or(|t| t.messages.is_empty());
    if !empty || !chat.has_runtime() {
        return None;
    }
    let mut line = row().key("suggestions").w_full().gap(6.0).flex_wrap();
    for (index, prompt) in prompts::suggestions(s).into_iter().enumerate() {
        let send = prompt.text;
        line = line.child(
            Button::new(prompt.label)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press_tx(move |s: &mut State, tx| actions::send(s, send.clone(), tx))
                .build(k)
                .key(format!("suggestion-{index}")),
        );
    }
    Some(line)
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let chat = &s.features.assistant.chat;
    let ready = chat.has_runtime();
    let area = TextArea::new(&chat.composer)
        .label(i18n::display("assistant.composer_placeholder"))
        .placeholder(i18n::display("assistant.composer_placeholder"))
        .width(None)
        .auto_grow(2, 8)
        .disabled(!ready)
        .on_edit(|s: &mut State| &mut s.features.assistant.chat.composer)
        .on_key(key)
        .on_change(|s: &mut State, _tx| {
            let chat = &mut s.features.assistant.chat;
            chat.mention_index = 0;
            if !chat.composer.text.contains('@') {
                chat.mention_dismissed = None;
            }
        })
        .build(k)
        .key("assistant-input");

    let mut bar = row().w_full().gap(4.0).items_center().child(
        Button::new("@")
            .control_size(ControlSize::Small)
            .help(i18n::display("assistant.mention.add"))
            .variant(ButtonVariant::Ghost)
            .disabled(!ready)
            .on_press_tx(start_mention)
            .build(k)
            .key("assistant-mention"),
    );
    bar = bar.children(toolbar::build(s, k, layer)).child(rune::spacer());
    let button = if chat.active_busy() {
        IconButton::new(&icons::SQUARE)
            .label(i18n::display("assistant.stop"))
            .help(i18n::display("assistant.stop"))
            .variant(IconButtonVariant::Neutral)
            .on_press(actions::stop)
    } else {
        IconButton::new(&icons::ARROW_UP)
            .label(i18n::display("assistant.send"))
            .help(i18n::display("assistant.send"))
            .variant(IconButtonVariant::Contrast)
            .disabled(!ready || chat.composer.text.trim().is_empty())
            .on_press_tx(submit)
    };
    bar = bar.child(button.build(k).key("assistant-send"));

    col()
        .key("assistant-composer")
        .w_full()
        .px(16.0)
        .pb(8.0)
        .gap(6.0)
        .children(suggestion_row(s, k))
        .children(mention_list(s, k))
        .child(area)
        .child(bar)
        .child(
            text(i18n::display("assistant.disclaimer"))
                .font(k.ty.small)
                .color(k.c.text_faint)
                .wrap(),
        )
}
