//! Which model answers, how hard it thinks and how it uses its tools.

use rune::{El, col, row};
use rune_kit::{
    Button, ButtonVariant, Combobox, ComboboxOption, ControlSize, IconButton, IconButtonVariant,
    Kit, Menu, MenuItem,
};

use super::chat::{Health, Selection};
use super::panel;
use super::runtime::{self, MODES};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const SEPARATOR: &str = "::";

fn health_dot(k: &Kit, health: Health) -> El {
    let (color, key) = match health {
        Health::Ok => (k.c.success.icon, "assistant.connection.ok"),
        Health::Checking => (k.c.warning.icon, "assistant.connection.checking"),
        Health::Error => (k.c.danger.icon, "assistant.connection.error"),
        Health::Unconfigured => (k.c.icon_faint, "assistant.connection.unconfigured"),
    };
    col()
        .key("assistant-health")
        .size(8.0, 8.0)
        .radius(4.0)
        .fill(color)
        .role("img")
        .label(i18n::display(key))
        .help(i18n::display(key))
}

fn model_select(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let chat = &s.features.assistant.chat;
    let options: Vec<ComboboxOption> = chat
        .endpoints
        .iter()
        .flat_map(|endpoint| {
            endpoint.models.iter().map(move |model| {
                let id = format!("{}{SEPARATOR}{model}", endpoint.id);
                let mut option = ComboboxOption::new(id, model.clone());
                option.detail = endpoint.name.clone();
                option
            })
        })
        .collect();
    let selection = chat.selection();
    let current = selection
        .endpoint_id
        .as_deref()
        .zip(selection.model.as_deref())
        .map(|(endpoint, model)| format!("{endpoint}{SEPARATOR}{model}"));
    Combobox::new("assistant-model", &chat.models, &options, |s: &mut State| {
        &mut s.features.assistant.chat.models
    })
    .label(i18n::display("assistant.runtime.model"))
    .current(current.as_deref())
    .placeholder(i18n::display("assistant.runtime.model_unset"))
    .search_placeholder(i18n::display("assistant.runtime.search_models"))
    .empty_message(i18n::display("assistant.runtime.model_unset"))
    .width(200.0)
    .on_choose(|s: &mut State, id, _tx| {
        let Some((endpoint, model)) = id.split_once(SEPARATOR) else { return };
        let next = Selection {
            endpoint_id: Some(endpoint.to_owned()),
            model: Some(model.to_owned()),
            ..s.features.assistant.chat.selection()
        };
        runtime::choose(s, next);
    })
    .build(k, layer)
}

fn effort_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let chat = &s.features.assistant.chat;
    let efforts = chat.efforts();
    if efforts.is_empty() {
        return None;
    }
    let default = i18n::display("assistant.runtime.reasoning_effort_provider_default");
    let current = efforts.iter().find(|e| **e == chat.effort).cloned().unwrap_or_default();
    let shown = if current.is_empty() { default.clone() } else { current.clone() };
    let title = i18n::display("assistant.runtime.reasoning_effort");
    let mut menu = Menu::new("assistant-effort").group_label(title.clone());
    for effort in std::iter::once(String::new()).chain(efforts.iter().cloned()) {
        let label = if effort.is_empty() { default.clone() } else { effort.clone() };
        menu = menu.item(
            MenuItem::new(label)
                .checked(effort == current)
                .on_select(move |s: &mut State| runtime::set_effort(s, effort.clone())),
        );
    }
    let trigger = Button::new(shown)
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .icon(&icons::SPARKLES)
        .help(title)
        .on_press(|s: &mut State| s.ui.toggle("assistant-effort"))
        .build(k)
        .key("assistant-effort-button");
    Some(
        menu.trigger(trigger)
            .open(s.ui.is_open("assistant-effort"))
            .on_close(|s: &mut State| s.ui.open = None)
            .build(k, layer),
    )
}

fn settings_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let chat = &s.features.assistant.chat;
    let mode = chat.selection().mode;
    let guided = mode == "guided";
    let scope = if chat.active.is_some() {
        "assistant.runtime.scope_session"
    } else {
        "assistant.runtime.scope_default"
    };
    let mut menu = Menu::new("assistant-runtime")
        .min_width(260.0)
        .group_label(i18n::display("assistant.runtime.playbook_mode"));
    for name in MODES {
        let mut item = MenuItem::new(i18n::display(&format!(
            "assistant.settings.playbook_mode_{name}"
        )))
        .checked(mode == name)
        .on_select(move |s: &mut State| {
            let next = Selection {
                mode: name.to_owned(),
                ..s.features.assistant.chat.selection()
            };
            runtime::choose(s, next);
        });
        if name == "guided" && guided {
            item = item.description(i18n::display("assistant.runtime.guided_hint"));
        }
        menu = menu.item(item);
    }
    menu = menu.separator().item(
        MenuItem::new(i18n::display("assistant.runtime.more_settings"))
            .description(i18n::display(scope))
            .icon(&icons::EXTERNAL_LINK)
            .on_select_tx(panel::open_settings),
    );
    let title = i18n::display("assistant.runtime.title");
    let toggle = |s: &mut State| s.ui.toggle("assistant-runtime");
    let trigger = if guided {
        Button::new(i18n::display("assistant.runtime.guided_badge"))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .icon(&icons::SLIDERS_HORIZONTAL)
            .help(i18n::display("assistant.runtime.guided_hint"))
            .on_press(toggle)
            .build(k)
    } else {
        IconButton::new(&icons::SLIDERS_HORIZONTAL)
            .label(title.clone())
            .help(title)
            .variant(IconButtonVariant::Ghost)
            .on_press(toggle)
            .build(k)
    };
    menu.trigger(trigger.key("assistant-runtime-button"))
        .open(s.ui.is_open("assistant-runtime"))
        .on_close(|s: &mut State| s.ui.open = None)
        .build(k, layer)
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let dot = health_dot(k, s.features.assistant.chat.health);
    let mut items = vec![row()
        .gap(6.0)
        .items_center()
        .child(dot)
        .child(model_select(s, k, layer))];
    items.extend(effort_menu(s, k, layer));
    items.push(settings_menu(s, k, layer));
    items
}
