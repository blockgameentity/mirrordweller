//! Choosing the model: a searchable list with a heading per endpoint.

use rune::{El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, icon, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Popover, TextInput};

use super::chat::{Chat, Selection};
use super::runtime;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

pub const MENU: &str = "assistant-models";

/// An endpoint and one of its models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub endpoint: String,
    pub heading: String,
    pub model: String,
}

/// The models matching the search, grouped by endpoint.
pub fn matching(chat: &Chat) -> Vec<Choice> {
    let query = chat.model_search.text.trim().to_lowercase();
    let mut found = Vec::new();
    for endpoint in &chat.endpoints {
        let all = endpoint.name.to_lowercase().contains(&query);
        let models = endpoint.models.iter().filter(|m| all || m.to_lowercase().contains(&query));
        found.extend(models.map(|model| Choice {
            endpoint: endpoint.id.clone(),
            heading: endpoint.name.clone(),
            model: model.clone(),
        }));
    }
    found
}

/// Opening the list also asks for the endpoints again: they may have been
/// edited in the settings since the panel appeared.
fn toggle(s: &mut State, tx: &mut Tx) {
    s.ui.toggle(MENU);
    if s.ui.is_open(MENU) {
        let chat = &mut s.features.assistant.chat;
        chat.model_search = TextEdit::default();
        chat.model_index = 0;
        runtime::load_endpoints(s);
        tx.focus("assistant-model-search", false);
    }
}

fn choose(s: &mut State, choice: Choice) {
    s.ui.open = None;
    let next = Selection {
        endpoint_id: Some(choice.endpoint),
        model: Some(choice.model),
        ..s.features.assistant.chat.selection()
    };
    runtime::choose(s, next);
}

fn key(s: &mut State, event: &KeyEvent, _tx: &mut Tx) -> bool {
    let mut found = matching(&s.features.assistant.chat);
    if found.is_empty() {
        return false;
    }
    let last = found.len() - 1;
    let chat = &mut s.features.assistant.chat;
    let at = chat.model_index.min(last);
    match event.key {
        Key::Down => chat.model_index = if at == last { 0 } else { at + 1 },
        Key::Up => chat.model_index = if at == 0 { last } else { at - 1 },
        Key::Enter => choose(s, found.swap_remove(at)),
        _ => return false,
    }
    true
}

fn list(s: &State, k: &Kit) -> El {
    let chat = &s.features.assistant.chat;
    let selection = chat.selection();
    let found = matching(chat);
    let at = chat.model_index.min(found.len().saturating_sub(1));
    let mut list = col()
        .key("assistant-model-list")
        .role("listbox")
        .label(i18n::display("assistant.runtime.model"))
        .w_full()
        .max_h(260.0)
        .scroll(ScrollSpec::default())
        .padding(4.0);
    if found.is_empty() {
        let none = text(i18n::display("assistant.runtime.model_unset"));
        return list.child(none.font(k.ty.small).color(k.c.text_muted).wrap().padding(8.0));
    }
    let mut group = None;
    for (index, choice) in found.into_iter().enumerate() {
        if group.as_ref() != Some(&choice.endpoint) {
            group = Some(choice.endpoint.clone());
            list = list.child(
                text(choice.heading.clone())
                    .key(format!("heading-{}", choice.endpoint))
                    .font(k.ty.small_medium)
                    .color(k.c.text_muted)
                    .truncate()
                    .w_full()
                    .px(8.0)
                    .pt(8.0)
                    .pb(4.0),
            );
        }
        let chosen = selection.endpoint_id.as_ref() == Some(&choice.endpoint)
            && selection.model.as_ref() == Some(&choice.model);
        let mut line = row()
            .key(format!("model-{}-{}", choice.endpoint, choice.model))
            .role("option")
            .label(choice.model.clone())
            .checked(chosen)
            .w_full()
            .h(30.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(6.0)
            .hover_fill(k.c.hover)
            .child(
                text(choice.model.clone())
                    .font(k.ty.ui)
                    .color(k.c.text_base)
                    .truncate()
                    .grow(1.0)
                    .w(0.0),
            );
        if chosen {
            line = line.child(icon(&icons::CHECK, 14.0).color(k.c.icon_muted));
        }
        if index == at {
            line = line.fill(k.c.hover);
        }
        list = list.child(line.on_press(move |s: &mut State| self::choose(s, choice.clone())));
    }
    list
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let chat = &s.features.assistant.chat;
    let shown = chat
        .selection()
        .model
        .unwrap_or_else(|| i18n::display("assistant.runtime.model_unset"));
    let name = i18n::display("assistant.runtime.model");
    let trigger = Button::new(shown)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .help(name.clone())
        .on_press_tx(toggle)
        .build(k)
        .key("assistant-model")
        .max_w(220.0);
    let open = s.ui.is_open(MENU);
    let mut popover = Popover::new(MENU)
        .label(name)
        .trigger(trigger)
        .padding(0.0)
        .open(open)
        .on_close(|s: &mut State| s.ui.open = None);
    if open {
        let search = i18n::display("assistant.runtime.search_models");
        let field = TextInput::new(&chat.model_search)
            .label(search.clone())
            .placeholder(search)
            .width(None)
            .on_edit(|s: &mut State| &mut s.features.assistant.chat.model_search)
            .on_change(|s: &mut State, _tx| s.features.assistant.chat.model_index = 0)
            .on_key(key)
            .build(k)
            .key("assistant-model-search");
        let header = col().w_full().padding(4.0).child(field);
        popover = popover.child(col().w(260.0).child(header).child(list(s, k)));
    }
    popover.build(k, layer)
}
