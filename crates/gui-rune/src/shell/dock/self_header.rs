//! The signed-in user at the top of the dock: status, status text, place and
//! the other saved accounts.

use rune::{El, TextEdit, Tx, col, el, icon, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu, TextInput};

use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice::{self, Context, Target};
use crate::state::State;
use crate::ui::icons;

/// VRChat allows this much.
const STATUS_TEXT_MAX: usize = 32;

fn begin_edit(s: &mut State, tx: &mut Tx) {
    let current = slice::read(s, |sh| super::facts::myself(s, sh))
        .map(|me| me.status_text)
        .unwrap_or_default();
    *slice::status_input(s) = TextEdit::new(current);
    slice::edit(s, |sh| sh.editing_status = true);
    tx.focus("self-status-input", false);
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
    let (me, editing, place, compact, name_color, isolated) = slice::read(s, |sh| {
        let me = super::facts::myself(s, sh)?;
        let facts = super::facts::of(&me, sh);
        let place = super::self_place::of(s, sh, &facts.location, &facts.destination);
        let color = super::colour::name(sh, &me, k);
        let isolated = sh.live.ancillary["gameIsolationState"]["enabled"] == true;
        Some((me, sh.editing_status, place, sh.prefs.compact, color, isolated))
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
        TextInput::new(&s.shell_status_input)
            .label(edit_label.clone())
            .width(None)
            .on_edit(slice::status_input)
            // Clicking away saves, as leaving the field did.
            .on_blur(|s: &mut State, _| {
                if slice::read(s, |sh| sh.editing_status) {
                    commit(s);
                }
            })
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
            .on_press_tx(begin_edit)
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
        .child(text(me.name.clone()).font(k.ty.ui_medium).color(name_color).truncate())
        .children(isolated.then(|| {
            text(i18n::display("game_isolation.badge"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .px(4.0)
                .radius(4.0)
                .border(1.0, k.c.border_muted)
        }))
        .child(icon(&icons::CHEVRON_DOWN, 12.0).color(k.c.icon_muted))
        // Something about the account needs looking at, in the menu below.
        .children(crate::features::selfprofile::standing_warning(s).map(|warning| {
            el().key("self-standing").size(6.0, 6.0).radius(3.0).fill(k.c.warning.icon).help(warning.label)
        }));
    let self_open = s.ui.is_open("shell-self");
    let mut self_menu = Menu::new("shell-self")
        .trigger(name_button)
        .open(self_open)
        .on_close(super::self_menu::close);
    if self_open {
        self_menu = super::self_menu::fill(s, self_menu);
    }
    let name_button = self_menu.build(k, layer);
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
    let accounts_open = s.ui.is_open("shell-accounts");
    let mut accounts_menu = Menu::new("shell-accounts")
        .trigger(more)
        .open(accounts_open)
        .on_close(super::self_menu::close);
    if accounts_open {
        accounts_menu = super::self_menu::accounts(s, accounts_menu);
    }
    let more = accounts_menu.build(k, layer);
    let size = if compact { 28.0 } else { 36.0 };
    Some(
        row()
            .key("self-header")
            .radius(8.0)
            .children(super::looks::nameplate(s, k, &me, 8.0))
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(12.0)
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
                    .child(super::looks::avatar(s, k, &me, size)),
            )
            .child(
                col()
                    .grow(1.0)
                    .w(0.0)
                    .gap(1.0)
                    .child(name_button)
                    .child(description)
                    .children(place.map(|place| super::self_place::line(k, place))),
            )
            .child(more)
            .on_secondary_press(|s: &mut State, at, _tx| {
                slice::edit_ui(s, |sh| sh.context = Some(Context { target: Target::Myself, at }));
            }),
    )
}

