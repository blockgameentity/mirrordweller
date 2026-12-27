//! The bar that acts on every selected member or ban.

use rune::{El, col, row, spacer, text};
use rune_kit::{ButtonVariant, Kit, Spinner, TextArea};

use super::actions::{self, Bulk};
use super::{Tab, can, record};
use crate::features::groups::host::str_of;
use crate::features::groups::widgets::{button, menu};
use crate::i18n;
use crate::state::State;

const NAMES: usize = 8;

fn names(s: &State, k: &Kit) -> El {
    let moderate = &s.features.groups.moderate;
    let table = moderate.table();
    let mut line = row().key("bulk-names").w_full().gap(4.0).items_center().flex_wrap();
    for user in table.selected.iter().take(NAMES) {
        let name = table
            .rows
            .iter()
            .find(|row| record::user_id(row) == user)
            .map_or_else(|| user.clone(), record::label);
        let remove = user.clone();
        line = line.child(
            crate::ui::chip(k, &format!("picked-{user}"), &format!("{name} \u{2715}"), false, move |s, _| {
                s.features.groups.moderate.table_mut().selected.remove(&remove);
            })
            .help(i18n::display("common.actions.remove")),
        );
    }
    if table.selected.len() > NAMES {
        let more = format!("+{}", table.selected.len() - NAMES);
        line = line.child(text(more).font(k.ty.small).color(k.c.text_muted));
    }
    line
}

fn role_menu(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let moderate = &s.features.groups.moderate;
    let label = if moderate.roles.is_empty() {
        i18n::display("dialog.group_member_moderation.choose_roles_placeholder")
    } else {
        i18n::display_with(
            "dialog.group_member_moderation.roles_count",
            &[("count", &moderate.roles.len().to_string())],
        )
    };
    let trigger = button(k, "bulk-roles-button", &label, ButtonVariant::Neutral, |s, _| {
        s.ui.toggle("bulk-roles");
    })
    .disabled(!can(&moderate.profile, "group-roles-assign"));
    let mut list = menu(s, "bulk-roles", trigger);
    for role in moderate.profile["roles"].as_array().into_iter().flatten() {
        let id = str_of(role, "id").to_owned();
        let on = moderate.roles.contains(&id);
        list = list.item(
            rune_kit::MenuItem::new(str_of(role, "name").to_owned()).checked(on).on_select_tx(
                move |s: &mut State, _| {
                    let roles = &mut s.features.groups.moderate.roles;
                    if !roles.remove(&id) {
                        roles.insert(id.clone());
                    }
                },
            ),
        );
    }
    list.build(k, layer)
}

pub fn bar(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let moderate = &s.features.groups.moderate;
    let running = moderate.progress.is_some();
    let status = match moderate.progress {
        Some((current, total)) => format!(
            "{} {current}/{total}",
            i18n::display("dialog.group_member_moderation.progress")
        ),
        None => i18n::display_with(
            "dialog.group_member_moderation.selected_users_count",
            &[("count", &moderate.table().selected.len().to_string())],
        ),
    };
    let mut head = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(text(status).font(k.ty.ui_medium).color(k.c.text_base));
    if running {
        head = head.child(Spinner::new().build(k));
    }
    head = head.child(spacer()).child(
        button(k, "bulk-clear", &i18n::display("common.actions.clear"), ButtonVariant::Neutral, |s, _| {
            s.features.groups.moderate.table_mut().selected.clear();
        })
        .disabled(running),
    );
    let act = |key: &str, action: Bulk, allowed: bool| {
        let variant = if matches!(action, Bulk::Kick | Bulk::Ban) {
            ButtonVariant::Danger
        } else {
            ButtonVariant::Neutral
        };
        let label = i18n::display(action.label_key());
        button(k, key, &label, variant, move |s, _| actions::ask_bulk(s, action.clone()))
            .disabled(running || !allowed)
    };
    let mut buttons = row().w_full().gap(6.0).items_center().flex_wrap();
    let manage = can(&moderate.profile, "group-members-manage");
    let bans = can(&moderate.profile, "group-bans-manage");
    let mut out = col()
        .key("bulk-bar")
        .w_full()
        .px(16.0)
        .py(8.0)
        .gap(8.0)
        .child(head)
        .child(names(s, k));
    if moderate.tab == Tab::Members {
        let assign = can(&moderate.profile, "group-roles-assign") && !moderate.roles.is_empty();
        let note = TextArea::new(&moderate.note)
            .rows(2)
            .label(i18n::display("dialog.group_member_moderation.notes"))
            .placeholder(i18n::display("dialog.group_member_moderation.note_placeholder"))
            .width(None)
            .on_edit(|s: &mut State| &mut s.features.groups.moderate.note)
            .build(k)
            .key("bulk-note");
        let save = Bulk::SaveNote(moderate.note.text.clone());
        out = out.child(
            row()
                .w_full()
                .gap(6.0)
                .items_end()
                .child(col().grow(1.0).w(0.0).max_w(560.0).child(note))
                .child(act("bulk-note-save", save, manage)),
        );
        buttons = buttons
            .child(role_menu(s, k, layer))
            .child(act("bulk-add-roles", Bulk::AddRoles, assign))
            .child(act("bulk-remove-roles", Bulk::RemoveRoles, assign))
            .child(spacer())
            .child(act("bulk-kick", Bulk::Kick, can(&moderate.profile, "group-members-remove")))
            .child(act("bulk-ban", Bulk::Ban, bans));
    } else {
        buttons = buttons.child(act("bulk-unban", Bulk::Unban, bans));
    }
    col().key("bulk").w_full().child(crate::ui::divider(k)).child(out.child(buttons))
}
