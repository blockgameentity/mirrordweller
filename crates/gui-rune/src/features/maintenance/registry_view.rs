//! The registry backup dialog.

use rune::{El, Tx, col, el, row, text};
use rune_kit::{ButtonVariant, Checkbox, Kit, Menu, MenuItem, TextInput};

use super::common::{self, Frame, button, str_at, words};
use super::registry;
use crate::state::State;
use crate::ui;

fn item(label: &str, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(words(label)).on_select_tx(move |s: &mut State, tx| {
        s.features.maintenance.menu = None;
        act(s, tx);
    })
}

fn menu(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    id: &str,
    items: impl IntoIterator<Item = MenuItem>,
) -> El {
    let toggle = id.to_owned();
    let trigger = ui::icon_button(k, format!("{id}-button"), &ui::icons::ELLIPSIS, &words("accessibility.more"), false, move |s, _tx| {
        let open = &mut s.features.maintenance.menu;
        *open = if open.as_deref() == Some(toggle.as_str()) { None } else { Some(toggle.clone()) };
    });
    let mut menu = Menu::new(id.to_owned())
        .trigger(trigger)
        .open(s.features.maintenance.menu.as_deref() == Some(id))
        .on_close(|s: &mut State| s.features.maintenance.menu = None);
    for item in items {
        menu = menu.item(item);
    }
    menu.build(k, layer)
}

/// What can be done with one backup.
fn backup_menu(s: &State, k: &Kit, layer: &mut Vec<El>, key: &str, busy: bool) -> El {
    let with = |label: &str, act: fn(&mut State, &mut Tx)| {
        let key = key.to_owned();
        item(label, move |s, tx| {
            s.features.maintenance.registry.selected = key.clone();
            act(s, tx);
        })
        .disabled(busy)
    };
    menu(s, k, layer, &format!("registry-menu-{key}"), [
        with("dialog.registry_backup.restore", registry::ask_restore).icon(&ui::icons::ROTATE_CCW),
        with("dialog.registry_backup.save_to_file", registry::save_to_file).icon(&ui::icons::DOWNLOAD),
        with("common.actions.delete", registry::ask_delete).icon(&ui::icons::TRASH2).danger(true),
    ])
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.maintenance.registry;
    let auto = Checkbox::new(data.auto_backup).on_toggle_tx(registry::set_auto_backup);
    let ask = Checkbox::new(data.ask_restore).on_toggle_tx(registry::set_ask_restore);
    let line = |check, key, id: &'static str| common::wrapping_check(k, check, &words(key)).key(id);
    let switches = col()
        .key("registry-switches")
        .w_full()
        .gap(8.0)
        .child(line(auto, "dialog.registry_backup.auto_backup", "registry-auto"))
        .child(line(ask, "dialog.registry_backup.ask_to_restore", "registry-ask"));
    let head = |label: &str| {
        text(words(label))
            .font(k.ty.small_medium)
            .color(k.c.text_muted)
    };
    let mut table = col().key("registry-table").w_full().child(
        row()
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(8.0)
            .child(head("dialog.registry_backup.name").grow(1.0))
            .child(head("dialog.registry_backup.date"))
            // Over the menus.
            .child(el().w(28.0)),
    );
    for backup in &data.backups {
        let key = str_at(backup, "key").to_owned();
        table = table.child(ui::divider(k).key(format!("registry-line-{key}")));
        let line = row()
            .key(format!("registry-{key}"))
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(8.0)
            .items_center()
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
            )
            .child(backup_menu(s, k, layer, &key, data.busy));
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
    let more = [
        item("common.actions.refresh", |s, _tx| registry::refresh(s)).icon(&ui::icons::REFRESH_CW),
        item("dialog.registry_backup.reset", registry::ask_reset).icon(&ui::icons::TRASH2).danger(true),
    ];
    let footer = vec![
        menu(s, k, layer, "registry-more", more),
        button(
            k,
            "registry-import",
            &words("dialog.registry_backup.restore_from_file"),
            ButtonVariant::Neutral,
            registry::ask_import,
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
