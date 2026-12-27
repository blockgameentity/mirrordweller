//! The invite request auto reply dialog.

use rune::{El, col, row};
use rune_kit::{ButtonVariant, Kit};

use super::frame::{Frame, button, field, line, note, retry, select, switch, waiting, wide_line};
use super::presence_model as model;
use super::presence_options as options;
use super::presence_parts::check;
use super::presence_view::key;
use super::reply::{self, ALL, OFF, SELECTED};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

fn toggle(list: &mut Vec<String>, item: &str) {
    match list.iter().position(|have| have == item) {
        Some(index) => {
            list.remove(index);
        }
        None => list.push(item.to_owned()),
    }
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.tooldialogs.reply;
    let body = match &data.load {
        Load::Idle | Load::Loading => vec![waiting(k, 240.0)],
        Load::Failed(error) => vec![note(k, error.clone()), retry(k, "reply-retry", reply::load)],
        Load::Ready => content(s, k, layer),
    };
    Frame {
        key: "presence-invite-requests",
        title: key("invite_request_auto_reply"),
        detail: Some(key("invite_request_auto_reply_description")),
        width: 600.0,
        body,
        footer: Vec::new(),
    }
    .build(k, layer);
}

fn content(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let values = &s.features.tooldialogs.reply.values;
    let on = values.mode != OFF;
    let title = key("auto_send_invites_for_request_invite");
    let mut body = vec![line(
        k,
        &title,
        Some(&key("auto_send_invites_description")),
        switch(k, "reply-on", &title, on, true, move |s, _tx| {
            reply::change(s, |values| {
                values.mode = if on { OFF } else { ALL }.to_owned();
            });
        }),
    )];
    if on {
        let label = key("allowlist_mode");
        let modes = vec![
            (ALL.to_owned(), key("all_favorite_friends")),
            (SELECTED.to_owned(), key("selected_favorite_groups")),
        ];
        body.push(wide_line(
            k,
            &label,
            &key("allowlist_mode_description"),
            select(s, k, layer, "reply-mode", &label, 220.0, modes, &values.mode, |s, mode, _tx| {
                reply::change(s, |values| values.mode = mode);
            }),
        ));
        if values.mode == SELECTED {
            body.push(groups(s, k));
        }
        body.push(statuses(s, k));
        body.push(message(s, k, layer));
    }
    body.push(note(k, key("automatic_replies_note")));
    body
}

fn groups(s: &State, k: &Kit) -> El {
    let chosen = &s.features.tooldialogs.reply.values.groups;
    let mut list = col().w_full().gap(4.0);
    for (value, shown) in options::friend_groups(s) {
        let pick = value.clone();
        list = list.child(check(
            k,
            format!("reply-group:{value}"),
            &shown,
            chosen.contains(&value),
            move |s| reply::change(s, |values| toggle(&mut values.groups, &pick)),
        ));
    }
    field(k, &key("selected_favorite_groups_label"), list)
}

fn statuses(s: &State, k: &Kit) -> El {
    let chosen = &s.features.tooldialogs.reply.values.statuses;
    let mut list = Vec::new();
    for (value, label) in model::STATUSES {
        list.push(check(
            k,
            format!("reply-status:{value}"),
            &i18n::display(label),
            chosen.iter().any(|have| have == value),
            move |s| reply::change(s, |values| toggle(&mut values.statuses, value)),
        ));
    }
    field(
        k,
        &key("allowed_statuses_label"),
        col()
            .w_full()
            .gap(4.0)
            .child(crate::ui::ticks(list))
            .child(note(k, key("allowed_statuses_description"))),
    )
}

fn message(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let data = &s.features.tooldialogs.reply;
    let slot = data.values.slot.as_str();
    let mut items = vec![(String::new(), i18n::display("dialog.invite_message.no_message"))];
    for (number, message) in &data.messages {
        let shown = if message.is_empty() {
            slot_name(*number)
        } else {
            format!("#{number} {message}")
        };
        items.push((number.to_string(), shown));
    }
    // A saved slot whose message is not here still has to be shown.
    let listed = items.iter().any(|(value, _)| value == slot);
    if let Ok(number) = slot.parse::<i64>() {
        if !listed {
            items.push((slot.to_owned(), slot_name(number)));
        }
    }
    let label = key("invite_message");
    let picker =
        select(s, k, layer, "reply-message", &label, 280.0, items, slot, |s, slot, _tx| {
            reply::change(s, |values| values.slot = slot);
        });
    let manage = button(
        k,
        "reply-manage",
        &i18n::display("dialog.edit_invite_messages.header"),
        ButtonVariant::Neutral,
        |s, tx| {
            super::close(s);
            crate::features::invites::edit_messages(s, tx);
        },
    );
    col()
        .w_full()
        .gap(6.0)
        .child(wide_line(k, &label, &key("invite_message_description"), picker))
        .child(row().child(manage))
}

fn slot_name(number: i64) -> String {
    i18n::display_with("dialog.invite_message.slot_value", &[("value", &number.to_string())])
}
