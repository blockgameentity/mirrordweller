//! The signed-in user at the top of the dock: status, status text, place and
//! the other saved accounts.

use rune::{El, TextEdit, col, icon, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu, TextInput};

use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice::{self, Context, Target};
use crate::state::State;
use crate::ui::{self, icons};

/// VRChat allows this much.
const STATUS_TEXT_MAX: usize = 32;

fn begin_edit(s: &mut State) {
    let current = slice::read(s, |sh| super::facts::myself(s, sh))
        .map(|me| me.status_text)
        .unwrap_or_default();
    *slice::status_input(s) = TextEdit::new(current);
    slice::edit(s, |sh| sh.editing_status = true);
}

/// Saves the typed status text, or drops the edit when nothing changed.
pub fn commit(s: &mut State) {
    let typed: String = slice::status_input(s).text.trim().chars().take(STATUS_TEXT_MAX).collect();
    slice::edit(s, |sh| sh.editing_status = false);
    let current = slice::read(s, |sh| super::facts::myself(s, sh))
        .map(|me| me.status_text)
        .unwrap_or_default();
    if typed != current {
        super::actions::set_status(
            s,
            None,
            Some(typed),
            "component.friends_sidebar.success.status_description_updated",
        );
    }
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let (me, editing, place, compact) = slice::read(s, |sh| {
        let me = super::facts::myself(s, sh)?;
        let facts = super::facts::of(&me, sh);
        let place = super::text::place(sh, &facts.location);
        Some((me, sh.editing_status, place, sh.prefs.compact))
    })?;
    let (id, name) = (me.id.clone(), me.name.clone());
    let status = i18n::display(match me.status.as_str() {
        "join me" => "dialog.user.status.join_me",
        "ask me" => "dialog.user.status.ask_me",
        "busy" => "dialog.user.status.busy",
        _ => "dialog.user.status.online",
    });
    let edit_label = i18n::display("component.friends_sidebar.modal.edit_status_description");
    let description = if editing {
        TextInput::new(&s.feed_date_from)
            .label(edit_label.clone())
            .width(None)
            .on_edit(slice::status_input)
            .build(k)
            .key("self-status-input")
            .on_key(|s: &mut State, ev, _tx| match ev.key {
                rune::Key::Enter => {
                    commit(s);
                    true
                }
                rune::Key::Escape => {
                    slice::edit(s, |sh| sh.editing_status = false);
                    true
                }
                _ => false,
            })
    } else {
        let shown = if me.status_text.is_empty() {
            i18n::display("dialog.user.action.edit_social_status")
        } else {
            me.status_text.clone()
        };
        row()
            .key("self-status")
            .role("button")
            .label(edit_label)
            .help(shown.clone())
            .radius(4.0)
            .hover_fill(k.c.hover)
            .on_press(begin_edit)
            .child(text(shown).font(k.ty.small).color(k.c.text_muted).truncate())
    };
    let name_button = row()
        .key("self-name")
        .role("button")
        .label(i18n::display("side_panel.self_menu"))
        .gap(4.0)
        .items_center()
        .radius(4.0)
        .hover_fill(k.c.hover)
        .on_press(|s: &mut State| s.ui.toggle("shell-self"))
        .child(text(me.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(k.c.icon_muted));
    let name_button = super::self_menu::fill(s, Menu::new("shell-self").trigger(name_button))
        .open(s.ui.is_open("shell-self"))
        .on_close(super::self_menu::close)
        .build(k, layer);
    let more = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::display("side_panel.self_more_actions"))
        .help(i18n::display("side_panel.self_more_actions"))
        .on_press_tx(|s: &mut State, tx| {
            crate::features::login::refresh_accounts(s, tx);
            s.ui.toggle("shell-accounts");
        })
        .build(k)
        .key("self-accounts");
    let more = super::self_menu::accounts(s, Menu::new("shell-accounts").trigger(more))
        .open(s.ui.is_open("shell-accounts"))
        .on_close(super::self_menu::close)
        .build(k, layer);
    let size = if compact { 28.0 } else { 36.0 };
    Some(
        row()
            .key("self-header")
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(8.0)
            .items_center()
            .child(
                row()
                    .key("self-open")
                    .role("button")
                    .label(format!("{name}, {status}"))
                    .help(status.clone())
                    .radius(size / 2.0)
                    .on_press_tx(move |s: &mut State, tx| {
                        crate::shell::inspect(s, Entity::User, &id, &name, tx);
                    })
                    .child(ui::avatar(s, k, &me, size)),
            )
            .child(
                col()
                    .grow(1.0)
                    .w(0.0)
                    .gap(1.0)
                    .child(name_button)
                    .child(description)
                    .children((!place.is_empty()).then(|| {
                        text(place).font(k.ty.small).color(k.c.text_faint).truncate()
                    })),
            )
            .child(more)
            .on_secondary_press(|s: &mut State, at, _tx| {
                slice::edit(s, |sh| sh.context = Some(Context { target: Target::Myself, at }));
            }),
    )
}

