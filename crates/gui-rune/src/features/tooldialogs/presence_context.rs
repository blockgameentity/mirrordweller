//! The editor of a room rule: when it matches, and what it then does.

use rune::{El, col, row};
use rune_kit::{ButtonVariant, Kit};
use serde_json::{Value, json};

use super::frame::{button, field, note, retry, select, waiting};
use super::presence;
use crate::i18n;
use super::presence_friends;
use super::presence_model as model;
use super::presence_options::{self as options, Choices};
use super::presence_parts as parts;
use super::presence_view::key;
use crate::accesstype::AccessType;
use crate::state::State;
use crate::store::Load;


fn preset_label(preset: &str) -> String {
    let suffix = model::PRESETS
        .iter()
        .find(|(value, _)| *value == preset)
        .map_or("preset_custom", |(_, suffix)| *suffix);
    key(suffix)
}

pub(super) fn instance_label(wire: &str) -> String {
    let wire = if wire == "groupOnly" { "groupMembers" } else { wire };
    let Some(kind) = AccessType::parse(wire) else { return wire.to_owned() };
    let label = kind.label().to_owned();
    if !wire.starts_with("group") || wire == "group" {
        return label;
    }
    let group = AccessType::Group.label();
    if label.starts_with(group) { label } else { format!("{group} {label}") }
}

pub(super) fn editor(s: &State, k: &Kit, layer: &mut Vec<El>, body: El, rule: &Value) -> El {
    let data = &s.features.tooldialogs.presence;
    let preset = rule["preset"].as_str().unwrap_or("alone");
    let mut presets: Choices = model::PRESETS
        .iter()
        .map(|(value, suffix)| ((*value).to_owned(), key(suffix)))
        .collect();
    if preset == "custom" {
        presets.push(("custom".to_owned(), preset_label("custom")));
    }
    let when = key("when");
    let mut body = body.child(field(
        k,
        &when,
        select(s, k, layer, "presence-preset", &when, 320.0, presets, preset, |s, value, _tx| {
            if value == "inSelectedGroupInstances" {
                options::load_joined(s);
            }
            presence::change(s, |rule| rule["preset"] = value.into());
        }),
    ));
    body = match preset {
        "friendCountAtLeast" => body.child(count(k, rule, "friendCountValue", "minimum_friends")),
        "playerCountAtLeast" => body.child(count(k, rule, "playerCountValue", "minimum_players")),
        "withSelectedGroups" => body.child(field(
            k,
            &key("friend_groups"),
            parts::checklist(
                k,
                data,
                "selectedGroups",
                &options::friend_groups(s),
                &model::strings(rule, "selectedGroups"),
            ),
        )),
        "inFavoriteWorlds" => body
            .child(field(
                k,
                &key("world_groups"),
                parts::checklist(
                    k,
                    data,
                    "selectedWorldGroups",
                    &options::world_groups(s),
                    &model::strings(rule, "selectedWorldGroups"),
                ),
            ))
            .child(note(k, key("world_groups_hint"))),
        "withSelectedFriend" => body.child(presence_friends::picker(s, k, rule)),
        "inSelectedGroupInstances" => body.child(field(k, &key("instance_groups"), joined(s, k, rule))),
        _ => body,
    };

    let chosen = model::strings(rule, "selectedInstanceTypes");
    let groups_only = preset == "inSelectedGroupInstances";
    let mut types = row().w_full().gap(20.0).flex_wrap();
    for wire in model::INSTANCE_TYPES {
        // "group" is what a hand-written rule may hold; it is not offered.
        if wire == "group" || (groups_only && !wire.starts_with("group")) {
            continue;
        }
        let stored = if wire == "groupOnly" { "groupOnly" } else { wire };
        types = types.child(parts::check(
            k,
            format!("presence-type:{stored}"),
            &instance_label(stored),
            chosen.iter().any(|have| have == stored),
            move |s| presence::change(s, |rule| model::toggle(rule, "selectedInstanceTypes", stored)),
        ));
    }
    body = body.child(field(
        k,
        &key("room_types"),
        col().w_full().gap(4.0).child(types).child(note(k, key("room_types_hint"))),
    ));
    parts::actions(s, k, layer, data, rule, body)
}

fn count(k: &Kit, rule: &Value, name: &'static str, label: &str) -> El {
    let value = rule[name].as_i64().unwrap_or(1).max(1);
    let step = move |by: i64| {
        move |s: &mut State, _tx: &mut rune::Tx| {
            presence::change(s, |rule| rule[name] = json!((value + by).max(1)));
        }
    };
    let title = i18n::display(&key(label));
    let named = |what: String| format!("{what}: {title}");
    let less = named(i18n::t("ui.presence.less", "Decrease"));
    let more = named(i18n::t("ui.presence.more", "Increase"));
    field(
        k,
        &key(label),
        row()
            .gap(8.0)
            .items_center()
            .child(button(k, "presence-less", "−", ButtonVariant::Neutral, step(-1)).label(less.clone()).help(less))
            .child(rune::text(value.to_string()).font(k.ty.ui_medium).color(k.c.text_base))
            .child(button(k, "presence-more", "+", ButtonVariant::Neutral, step(1)).label(more.clone()).help(more)),
    )
}

/// A failed read stays failed until it is forgotten.
fn rejoin(s: &mut State) {
    s.features.tooldialogs.options.joined_load = Load::Idle;
    options::load_joined(s);
}

fn joined(s: &State, k: &Kit, rule: &Value) -> El {
    let data = &s.features.tooldialogs.presence;
    let options = &s.features.tooldialogs.options;
    let chosen = model::strings(rule, "selectedInstanceGroupIds");
    match &options.joined_load {
        Load::Loading => waiting(k, 40.0),
        Load::Failed(error) => col()
            .gap(8.0)
            .child(note(k, error.clone()))
            .child(retry(k, "presence-groups-retry", rejoin)),
        // A rule already on this preset asks as soon as it is shown.
        Load::Idle => waiting(k, 40.0).on_visible(|s: &mut State, on, _tx| {
            if on {
                options::load_joined(s);
            }
        }),
        Load::Ready => {
            parts::checklist(k, data, "selectedInstanceGroupIds", &options.joined, &chosen)
        }
    }
}
