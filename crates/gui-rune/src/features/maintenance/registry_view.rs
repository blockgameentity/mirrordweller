//! The registry backup dialog.

use rune::{El, col, row, text};
use rune_kit::{ButtonVariant, Checkbox, Kit, TextInput};

use super::common::{self, Frame, button, str_at, words};
use super::registry;
use crate::state::State;

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.maintenance.registry;
    let auto = Checkbox::new(data.auto_backup).on_toggle_tx(registry::set_auto_backup);
    let ask = Checkbox::new(data.ask_restore).on_toggle_tx(registry::set_ask_restore);
    let line = |check, key, id: &'static str| common::wrapping_check(k, check, &words(key)).key(id);
    let switches = col()
        .w_full()
        .gap(8.0)
        .child(line(auto, "dialog.registry_backup.auto_backup", "registry-auto"))
        .child(line(ask, "dialog.registry_backup.ask_to_restore", "registry-ask"));
    let head = |label: &str| {
        text(words(label))
            .font(k.ty.small_medium)
            .color(k.c.text_muted)
    };
    let mut table = col().w_full().child(
        row()
            .w_full()
            .px(8.0)
            .child(head("dialog.registry_backup.name").grow(1.0))
            .child(head("dialog.registry_backup.date")),
    );
    for backup in &data.backups {
        let key = str_at(backup, "key").to_owned();
        let selected = data.selected == key;
        let pick = key.clone();
        let mut line = row()
            .key(format!("registry-{key}"))
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(8.0)
            .items_center()
            .radius(6.0)
            .hover_fill(k.c.hover)
            .on_press(move |s: &mut State| {
                s.features.maintenance.registry.selected = pick.clone();
            })
            .child(
                text(str_at(backup, "name"))
                    .font(k.ty.ui)
                    .color(k.c.text_base)
                    .grow(1.0),
            )
            .child(
                text(common::date(str_at(backup, "date")))
                    .font(k.ty.ui)
                    .color(k.c.text_muted),
            );
        if selected {
            line = line.fill(k.c.layer_01);
        }
        table = table.child(line);
    }
    let mut body = vec![switches, table];
    if !data.status.is_empty() {
        body.push(common::note(k, data.status.clone()));
    }
    if let Some(edit) = &data.naming {
        let input = TextInput::new(edit)
            .label(words("prompt.backup_name.description"))
            .width(None)
            .on_edit(|s: &mut State| {
                s.features
                    .maintenance
                    .registry
                    .naming
                    .get_or_insert_with(Default::default)
            })
            .on_submit(registry::create)
            .build(k)
            .key("registry-name");
        body.push(common::heading(k, words("prompt.backup_name.header")));
        body.push(input);
        body.push(common::actions([
            button(
                k,
                "registry-name-cancel",
                &words("common.actions.cancel"),
                ButtonVariant::Neutral,
                |s, _tx| s.features.maintenance.registry.naming = None,
            ),
            button(
                k,
                "registry-name-save",
                &words("common.actions.save"),
                ButtonVariant::Contrast,
                registry::create,
            ),
        ]));
    }
    let mut picked = Vec::new();
    if registry::picked(data).is_some() && !data.busy {
        picked.push(button(
            k,
            "registry-restore",
            &words("dialog.registry_backup.restore"),
            ButtonVariant::Outline,
            registry::ask_restore,
        ));
        picked.push(button(
            k,
            "registry-export",
            &words("dialog.registry_backup.save_to_file"),
            ButtonVariant::Outline,
            registry::save_to_file,
        ));
        picked.push(button(
            k,
            "registry-delete",
            &words("common.actions.delete"),
            ButtonVariant::Danger,
            registry::ask_delete,
        ));
    }
    if !picked.is_empty() {
        body.push(common::actions(picked));
    }
    let footer = vec![
        button(
            k,
            "registry-reset",
            &words("dialog.registry_backup.reset"),
            ButtonVariant::Neutral,
            registry::ask_reset,
        ),
        button(
            k,
            "registry-import",
            &words("dialog.registry_backup.restore_from_file"),
            ButtonVariant::Neutral,
            registry::ask_import,
        ),
        button(
            k,
            "registry-refresh",
            &words("common.actions.refresh"),
            ButtonVariant::Outline,
            |s, _tx| registry::refresh(s),
        ),
        button(
            k,
            "registry-create",
            &words("dialog.registry_backup.backup"),
            ButtonVariant::Contrast,
            registry::ask_name,
        ),
    ];
    Frame {
        name: "registry-backup",
        title: words("dialog.registry_backup.header"),
        detail: None,
        width: 620.0,
        body,
        footer,
        close: Some(&common::closes),
    }
    .build(k, layer);
}
