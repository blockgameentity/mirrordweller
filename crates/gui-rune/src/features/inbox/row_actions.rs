//! The answer buttons of a row and what goes into its menu.

use rune::{El, el};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem};

use crate::i18n;
use crate::state::State;
use crate::ui::icons;

use super::actions::{self, Act};
use super::model::{Note, wants_answer};
use super::ops_answers;

pub(super) fn button(k: &Kit, id: &str, kind: &str, act: Act, busy: bool) -> El {
    let main = matches!(act, Act::Accept | Act::SendInvite | Act::Join);
    let variant = if main { ButtonVariant::Neutral } else { ButtonVariant::Ghost };
    let (key, label, id) = (act.key(), act.label(kind), id.to_owned());
    Button::new(label)
        .variant(variant)
        .control_size(ControlSize::Small)
        .disabled(busy)
        .on_press_tx(move |s: &mut State, tx| act.run(s, &id, tx))
        .build(k)
        .key(format!("act-{key}"))
}

pub(super) fn menu(s: &State, k: &Kit, layer: &mut Vec<El>, note: Note, items: Vec<Act>) -> El {
    let id = note.id();
    if items.is_empty() {
        // As wide as the "…" button, so times and answers line up down the list.
        return el().size(24.0, 24.0);
    }
    let key = format!("inbox-more-{id}");
    let toggle = key.clone();
    let trigger = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::display("side_panel.notification_center.more_actions"))
        .help(i18n::display("side_panel.notification_center.more_actions"))
        .on_press(move |s: &mut State| s.ui.toggle(&toggle))
        .build(k)
        .key(format!("{key}-button"));
    let kind = note.kind();
    let mut menu = Menu::new(key.clone())
        .trigger(trigger)
        .open(s.ui.is_open(&key))
        .on_close(|s: &mut State| s.ui.open = None);
    for act in items {
        let local = act == Act::Delete;
        let scope = if local {
            "view.notification.action_scope.local"
        } else {
            "view.notification.action_scope.vrchat"
        };
        let id = id.clone();
        menu = menu.item(
            MenuItem::new(act.label(&kind))
                .key(act.key())
                .description(i18n::display(scope))
                .danger(local)
                .on_select_tx(move |s: &mut State, tx| {
                    s.ui.open = None;
                    act.run(s, &id, tx);
                }),
        );
    }
    menu.build(k, layer)
}

/// The buttons on the row and what goes into its menu.
pub(super) fn split(s: &State, note: Note, now: i64) -> (Vec<Act>, Vec<Act>) {
    let me = s.store.me();
    let mut offered = actions::offered(note, me, ops_answers::can_invite_here(s), now);
    let inline = if wants_answer(&note.kind()) && note.kind() != "group.invite" { 3 } else { 2 };
    let mut rest = offered.split_off(offered.len().min(inline));
    let marked = offered.iter().chain(&rest).any(|a| *a == Act::MarkSeen);
    if note.unseen(now)
        && note.kind() != "friendRequest"
        && !marked
        && note.dismiss_response().is_none()
    {
        rest.insert(0, Act::MarkSeen);
    }
    if actions::deletable(note, now) {
        rest.push(Act::Delete);
    }
    (offered, rest)
}

