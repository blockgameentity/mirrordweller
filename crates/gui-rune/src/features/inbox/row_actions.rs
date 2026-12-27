//! The answer buttons of a row and what goes into its menu.

use rune::{El, el};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem};

use crate::i18n;
use crate::notifications as rules;
use crate::state::State;
use crate::ui::icons;

use super::actions::{self, Act};
use super::model::Note;
use super::ops_answers;

/// How wide and tall an icon button is.
const ICON: f32 = 28.0;
const UNSUBSCRIBE: &str = "view.notification.responses.unsubscribe_announcements";

pub(super) fn button(k: &Kit, id: &str, kind: &str, act: Act, busy: bool) -> El {
    let (key, label, id) = (act.key(), act.label(kind), id.to_owned());
    Button::new(label)
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .disabled(busy)
        .on_press_tx(move |s: &mut State, tx| act.run(s, &id, tx))
        .build(k)
        .key(format!("act-{key}"))
}

fn menu_key(id: &str) -> String {
    format!("inbox-more-{id}")
}

/// Right-clicking the row opens its menu, when it has one.
pub(super) fn right_click(row: El, id: &str, has_menu: bool) -> El {
    if has_menu { crate::ui::right_click(row, menu_key(id)) } else { row }
}

pub(super) fn menu(s: &State, k: &Kit, layer: &mut Vec<El>, note: Note, items: Vec<Act>) -> El {
    let id = note.id();
    if items.is_empty() {
        // As wide as the "…" button, so times and answers line up down the list.
        return el().size(ICON, ICON);
    }
    let key = menu_key(&id);
    let toggle = key.clone();
    let trigger = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::display("side_panel.notification_center.more_actions"))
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
                .icon(act.icon())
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

/// Where the answers of a row go.
pub(super) struct Answers {
    /// Named buttons: what the sender waits for.
    pub inline: Vec<Act>,
    /// Puts the row away, as an icon at its end.
    pub close: Option<Act>,
    /// The menu.
    pub rest: Vec<Act>,
}

pub(super) fn split(s: &State, note: Note, now: i64) -> Answers {
    let offered = actions::offered(note, s.store.me(), ops_answers::can_invite_here(s), now);
    let asks = rules::awaits_answer(&note.kind());
    let dismiss = |act: &Act| match act {
        Act::Respond(it) => it.kind == "delete",
        Act::Hide => !asks,
        _ => false,
    };
    let aside = |act: &Act| match act {
        Act::DeclineWithMessage { .. } => true,
        // The name and the picture already open the sender's profile.
        Act::Respond(it) if it.kind == "link" => {
            it.data.as_str().and_then(|link| link.strip_prefix("user:")) == Some(note.sender_id().as_str())
        }
        Act::Respond(it) => rules::response_label(&it.text, &it.kind) == UNSUBSCRIBE,
        _ => false,
    };
    let mut answers = Answers { inline: Vec::new(), close: None, rest: Vec::new() };
    for act in offered {
        if dismiss(&act) || act == Act::MarkSeen {
            // Dismissing also marks as read, so it is the one kept.
            if answers.close.is_none() || dismiss(&act) {
                answers.close = Some(act);
            }
        } else if aside(&act) || answers.inline.len() == 2 {
            answers.rest.push(act);
        } else {
            answers.inline.push(act);
        }
    }
    if answers.close.is_none() && note.unseen(now) && note.kind() != "friendRequest" {
        answers.close = Some(Act::MarkSeen);
    }
    if actions::deletable(note, now) {
        answers.rest.push(Act::Delete);
    }
    answers
}

/// The icon that puts a row away, or the room it would take.
pub(super) fn close_button(k: &Kit, id: &str, kind: &str, act: Option<Act>, busy: bool) -> El {
    let Some(act) = act else { return el().size(ICON, ICON) };
    let picture = if act == Act::MarkSeen { &icons::CHECK } else { &icons::X };
    let (key, label, id) = (act.key(), act.label(kind), id.to_owned());
    IconButton::new(picture)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .disabled(busy)
        .on_press_tx(move |s: &mut State, tx| act.run(s, &id, tx))
        .build(k)
        .key(format!("act-{key}"))
}
