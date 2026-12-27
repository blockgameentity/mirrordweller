//! The schedule and room rule dialogs: the list of rules beside the editor.

use rune::{Color, El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit};
use serde_json::Value;

use super::frame::{Frame, button, field, note, nothing, select, split, switch, waiting, words};
use super::presence::{self, Presence};
use super::presence_model as model;
use super::{presence_context, presence_parts as parts, presence_time};
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

pub(super) fn key(suffix: &str) -> String {
    words(&format!("view.tools.social_automation.{suffix}"))
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.tooldialogs.presence;
    let time = data.time;
    let (name, title, detail) = if time {
        ("presence-schedule", "status_schedule", "status_schedule_description")
    } else {
        ("presence-room-rules", "room_status_rules", "room_status_rules_description")
    };
    let body = match &data.load {
        Load::Idle | Load::Loading => vec![waiting(k, 240.0)],
        Load::Failed(error) => vec![
            note(k, error.clone()),
            row().child(button(
                k,
                "presence-retry",
                &words("common.action.retry"),
                ButtonVariant::Neutral,
                move |s, _tx| presence::load(s, time),
            )),
        ],
        Load::Ready => {
            let editor = data.current().map(|rule| editor(s, k, layer, data, rule));
            match editor {
                _ if data.rules.is_empty() => vec![empty(k, time)],
                Some(editor) => vec![split(rules(k, data), editor)],
                None => vec![rules(k, data)],
            }
        }
    };
    Frame { key: name, title: key(title), detail: Some(key(detail)), width: 760.0, body, footer: Vec::new() }
        .build(k, layer);
}

fn empty(k: &Kit, time: bool) -> El {
    let (title, detail) = if time {
        ("empty_state.schedule_rules_title", "empty_state.schedule_rules_description")
    } else {
        ("empty_state.context_rules_title", "empty_state.context_rules_description")
    };
    nothing(k, &icons::CALENDAR, title, detail, add_button(k))
}

fn title_of(rule: &Value, time: bool) -> String {
    match rule["label"].as_str().filter(|label| !label.trim().is_empty()) {
        Some(label) => label.to_owned(),
        None => key(if time { "schedule_rule_default" } else { "room_rule_default" }),
    }
}

/// What the rule does, in one line.
pub(super) fn summary(rule: &Value) -> String {
    let mut parts = Vec::new();
    if let Some((_, label)) =
        model::STATUSES.iter().find(|(value, _)| model::status(rule) == Some(*value))
    {
        parts.push(words(label));
    }
    if model::description(rule).is_some() {
        parts.push(key("signature"));
    }
    if parts.is_empty() { key("do_not_change") } else { parts.join(" · ") }
}

fn rules(k: &Kit, data: &Presence) -> El {
    let time = data.time;
    let remove = key(if time { "remove_schedule_rule" } else { "remove_room_rule" });
    let (title, detail) = if time {
        ("schedule_rules", "schedule_rules_description")
    } else {
        ("room_social_rules", "room_social_rules_description")
    };
    let mut list = col()
        .gap(6.0)
        .child(text(key(title)).font(k.ty.ui_medium).color(k.c.text_base))
        .child(note(k, key(detail)).pb(4.0));
    for rule in &data.rules {
        let id = model::id_of(rule).to_owned();
        let selected = id == data.selected;
        let name = title_of(rule, time);
        let on = model::enabled(rule);
        let (toggle, pick, gone) = (id.clone(), id.clone(), id.clone());
        let words = col()
            .w_full()
            .gap(1.0)
            .child(text(name.clone()).font(k.ty.ui).color(k.c.text_base).truncate().w_full())
            .child(text(summary(rule)).font(k.ty.small).color(k.c.text_muted).truncate().w_full());
        let label = el()
            .key(format!("presence-pick:{id}"))
            .role("button")
            .grow(1.0)
            .w(0.0)
            .child(words)
            .on_press(move |s: &mut State| s.features.tooldialogs.presence.select(&pick));
        list = list.child(
            row()
                .w_full()
                .gap(8.0)
                .px(8.0)
                .py(6.0)
                .radius(6.0)
                .fill(if selected { k.c.hover } else { Color::TRANSPARENT })
                .items_center()
                .child(switch(k, &format!("presence-on:{id}"), &name, on, true, move |s, _tx| {
                    presence::set_enabled(s, &toggle, !on);
                }))
                .child(label)
                .child(
                    IconButton::new(&icons::TRASH2)
                        .variant(rune_kit::IconButtonVariant::GhostMuted)
                        .label(remove.clone())
                        .help(remove.clone())
                        .on_press(move |s: &mut State| presence::remove(s, &gone))
                        .build(k)
                        .key(format!("presence-remove:{id}")),
                ),
        );
    }
    // As wide as its words, not as the list.
    list.child(row().child(add_button(k)))
}

fn add_button(k: &Kit) -> El {
    Button::new(key("add_rule"))
        .icon(&icons::PLUS)
        .variant(ButtonVariant::Neutral)
        .on_press(presence::add)
        .build(k)
        .key("presence-add")
}

fn editor(s: &State, k: &Kit, layer: &mut Vec<El>, data: &Presence, rule: &Value) -> El {
    let time = data.time;
    let name = key("rule_name");
    let priorities = model::PRIORITIES
        .iter()
        .map(|(value, label)| (value.to_string(), words(label)))
        .collect();
    let current = model::priority(rule, if time { 700 } else { 400 }).to_string();
    let edit = parts::input(k, "presence-name", &name, &data.fields.name, |f| &mut f.name, |s, text| {
        presence::change(s, |rule| rule["label"] = Value::String(text));
    });
    let priority = select(
        s,
        k,
        layer,
        "presence-priority",
        &key("priority"),
        140.0,
        priorities,
        &current,
        |s, value, _tx| {
            if let Ok(value) = value.parse::<i64>() {
                presence::change(s, |rule| rule["priority"] = value.into());
            }
        },
    );
    let header = row()
        .w_full()
        .gap(8.0)
        .items_end()
        .child(field(k, &name, edit).grow(1.0).w(0.0))
        .child(field(k, &key("priority"), priority).w(140.0));
    let body =
        col().key(format!("presence-editor:{}", data.selected)).w_full().gap(10.0).child(header);
    if time {
        presence_time::editor(s, k, layer, body, data, rule)
    } else {
        presence_context::editor(s, k, layer, body, rule)
    }
}
