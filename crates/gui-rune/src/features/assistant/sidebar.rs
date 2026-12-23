//! The list of conversations, by age.

use chrono::{DateTime, Local, TimeZone};
use rune::{El, Key, ScrollSpec, TextEdit, col, icon, row, text};
use rune_kit::{
    context_menu, Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit,
    MenuItem, Spinner, TextInput,
};

use super::actions;
use super::chat::Summary;
use crate::assistant::{group_of, GroupKey, Session};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// Today's first moment in milliseconds.
fn today_start() -> i64 {
    let midnight = Local::now().date_naive().and_hms_opt(0, 0, 0);
    midnight
        .and_then(|at| Local.from_local_datetime(&at).earliest())
        .map_or(0, |at| at.timestamp_millis())
}

fn group(session: &Summary, today: i64) -> GroupKey {
    let updated_at = DateTime::parse_from_rfc3339(&session.updated_at)
        .map_or(0, |at| at.timestamp_millis());
    group_of(&Session { pinned: session.pinned, updated_at, ..Session::default() }, today)
}

fn title_of(session: &Summary) -> String {
    if session.title.is_empty() {
        i18n::display("assistant.untitled")
    } else {
        session.title.clone()
    }
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>, width: f32) -> El {
    let chat = &s.features.assistant.chat;
    let mut list = col().w_full().px(8.0).pb(8.0).gap(1.0);
    if chat.sessions.is_empty() {
        list = list.child(
            text(i18n::display("assistant.sessions_empty"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .wrap()
                .px(8.0)
                .py(12.0),
        );
    }
    let today = today_start();
    for key in GroupKey::ORDER {
        let members: Vec<&Summary> =
            chat.sessions.iter().filter(|x| group(x, today) == key).collect();
        if members.is_empty() {
            continue;
        }
        list = list.child(
            text(i18n::display(&format!("assistant.session_group.{}", key.key())))
                .key(format!("group-{}", key.key()))
                .font(k.ty.small_medium)
                .color(k.c.text_faint)
                .px(8.0)
                .pt(10.0)
                .pb(2.0),
        );
        for session in members {
            list = list.child(session_row(s, k, layer, session));
        }
    }
    col()
        .key("assistant-sidebar")
        .w(width)
        .h_full()
        .min_h(0.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], k.c.border_muted)
        .child(
            col().w_full().padding(8.0).child(
                Button::new(i18n::display("assistant.new_chat"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .icon(&icons::PLUS)
                    .on_press_tx(actions::new_chat)
                    .build(k)
                    .key("assistant-new"),
            ),
        )
        .child(
            col()
                .key("assistant-sessions")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
}

fn session_row(s: &State, k: &Kit, layer: &mut Vec<El>, session: &Summary) -> El {
    let chat = &s.features.assistant.chat;
    let id = session.id.clone();
    if let Some((_, edit)) = chat.renaming.as_ref().filter(|(renaming, _)| *renaming == id) {
        return TextInput::new(edit)
            .label(i18n::display("assistant.session_menu.rename"))
            .width(None)
            .on_edit(|s: &mut State| {
                let renaming = &mut s.features.assistant.chat.renaming;
                &mut renaming.get_or_insert_with(Default::default).1
            })
            .on_submit(|s: &mut State, _tx| actions::commit_rename(s))
            .on_key(|s: &mut State, event, _tx| {
                let escape = event.key == Key::Escape;
                if escape {
                    s.features.assistant.chat.renaming = None;
                }
                escape
            })
            .build(k)
            .key("assistant-rename")
            .on_focus_change(|s: &mut State, focused, _tx| {
                if !focused {
                    actions::commit_rename(s);
                }
            });
    }
    let title = title_of(session);
    let active = chat.active.as_deref() == Some(id.as_str());
    let menu_key = format!("assistant-session-menu-{id}");
    let (open_id, rename_id) = (id.clone(), id.clone());
    let current = session.title.clone();
    let (more, secondary) = (menu_key.clone(), menu_key.clone());
    let mut line = row()
        .key(format!("assistant-session-{id}"))
        .role("button")
        .label(title.clone())
        .checked(active)
        .focusable(true)
        .w_full()
        .h(32.0)
        .pl(8.0)
        .pr(2.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| actions::open_session(s, &open_id, tx))
        .on_secondary_press(move |s: &mut State, _, _tx| s.ui.toggle(&secondary))
        .on_double_press(move |s: &mut State| {
            s.features.assistant.chat.renaming =
                Some((rename_id.clone(), TextEdit::new(current.clone())));
        });
    if active {
        line = line.fill(k.c.surface_raised);
    }
    if chat.is_busy(&id) {
        line = line.child(Spinner::new().build(k));
    } else if session.pinned {
        line = line.child(icon(&icons::PIN, 12.0).color(k.c.icon_faint));
    }
    let line = line
        .child(
            text(title)
                .font(k.ty.ui)
                .color(if active { k.c.text_base } else { k.c.text_muted })
                .truncate()
                .grow(1.0)
                .w(0.0),
        )
        .child(
            IconButton::new(&icons::ELLIPSIS)
                .label(i18n::display("assistant.session_menu.more"))
                .help(i18n::display("assistant.session_menu.more"))
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut State| s.ui.toggle(&more))
                .build(k)
                .key("more"),
        );
    if !s.ui.is_open(&menu_key) {
        return line;
    }
    let pinned = session.pinned;
    let (pin_id, edit_id, delete_id) = (id.clone(), id.clone(), id.clone());
    let current = session.title.clone();
    let pin = if pinned { "assistant.session_menu.unpin" } else { "assistant.session_menu.pin" };
    let menu = context_menu(menu_key, line, None)
        .item(
            MenuItem::new(i18n::display(pin))
                .icon(&icons::PIN)
                .on_select(move |s: &mut State| {
                    actions::set_pinned(s, pin_id.clone(), !pinned);
                }),
        )
        .item(
            MenuItem::new(i18n::display("assistant.session_menu.rename"))
                .icon(&icons::PENCIL)
                .on_select(move |s: &mut State| {
                    s.features.assistant.chat.renaming =
                        Some((edit_id.clone(), TextEdit::new(current.clone())));
                }),
        )
        .separator()
        .item(
            MenuItem::new(i18n::display("common.actions.delete"))
                .icon(&icons::TRASH2)
                .danger(true)
                .on_select(move |s: &mut State| actions::delete(s, delete_id.clone())),
        )
        .open(true)
        .on_close(|s: &mut State| s.ui.open = None);
    menu.build(k, layer)
}
