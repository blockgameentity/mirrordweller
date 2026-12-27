//! The dialog that arranges the sidebar's pins.

mod lines;

use std::rc::Rc;

use rune::{El, TextEdit, col, icon, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Dialog, IconButton, IconButtonVariant, Kit};
use rune_kit::{Menu, MenuItem};

use super::layout::{Dashboard, Layout, Leaf, Node};
use self::lines::{folder_line, item_line, tool};
use super::{current, folder_title, glyph, save, title};
use crate::i18n;
use crate::shell::slice;
use crate::state::State;
use crate::ui::{icon_table, icons};

const DIALOG: &str = "shell-nav";

/// What the dialog is editing.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub layout: Layout,
    /// The folder whose name is in the dialog's input.
    pub renaming: Option<String>,
}

pub fn open(s: &mut State) {
    let (layout, _) = current(s);
    slice::edit(s, |sh| {
        sh.nav_draft = Some(Draft { layout, renaming: None });
        sh.submenu = None;
    });
    s.ui.open = Some(DIALOG.into());
}

fn close(s: &mut State) {
    slice::edit(s, |sh| {
        sh.nav_draft = None;
        sh.submenu = None;
    });
    s.ui.open = None;
}

fn change(s: &mut State, f: impl FnOnce(&mut Layout)) {
    slice::edit(s, |sh| {
        sh.submenu = None;
        if let Some(draft) = sh.nav_draft.as_mut() {
            f(&mut draft.layout);
        }
    });
}

fn commit_name(s: &mut State) {
    let typed = s.shell_dialog_input.text.trim().to_owned();
    let Some(folder) = slice::edit(s, |sh| sh.nav_draft.as_mut()?.renaming.take()) else { return };
    if typed.is_empty() {
        return;
    }
    change(s, |layout| {
        for node in &mut layout.nodes {
            if let Node::Folder { id, name, name_key, .. } = node {
                if *id == folder {
                    name.clone_from(&typed);
                    name_key.clear();
                }
            }
        }
    });
}

/// A small button that opens a menu; `build` fills it.
pub(in crate::shell) fn menu_button(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: String,
    picture: &'static rune::Icon,
    label: &str,
    build: impl FnOnce(Menu) -> Menu,
) -> El {
    let open = slice::read(s, |sh| sh.submenu.as_deref() == Some(key.as_str()));
    let toggle = key.clone();
    let trigger = IconButton::new(picture)
        .variant(IconButtonVariant::GhostMuted)
        .label(label)
        .help(label)
        .on_press(move |s: &mut State| {
            let toggle = toggle.clone();
            slice::edit(s, |sh| {
                sh.submenu = (sh.submenu.as_ref() != Some(&toggle)).then_some(toggle);
            });
        })
        .build(k)
        .key(format!("{key}-button"));
    let menu = Menu::new(key)
        .trigger(trigger)
        .open(open)
        .on_close(|s: &mut State| slice::edit(s, |sh| sh.submenu = None));
    let menu = if open { build(menu) } else { menu };
    menu.build(k, layer)
}

/// The icons a pin, folder or tab can wear.
pub(in crate::shell) fn icon_menu(
    mut menu: Menu,
    chosen: &str,
    pick: impl Fn(&mut State, String) + 'static,
) -> Menu {
    let pick = Rc::new(pick);
    for (key, name) in crate::navicons::NAV_ICON_ENTRIES {
        let pick = Rc::clone(&pick);
        menu = menu.item(
            MenuItem::new(*name)
                .icon(icon_table::by_name(key))
                .checked(*key == chosen)
                .on_select(move |s: &mut State| {
                    slice::edit(s, |sh| sh.submenu = None);
                    pick(s, (*key).to_owned());
                }),
        );
    }
    menu
}

fn set_icon(layout: &mut Layout, target: &str, value: &str) {
    for node in &mut layout.nodes {
        match node {
            Node::Item(leaf) if leaf.key == target => value.clone_into(&mut leaf.icon),
            Node::Item(_) => {}
            Node::Folder { id, icon, items, .. } => {
                if id == target {
                    value.clone_into(icon);
                }
                for leaf in items.iter_mut().filter(|leaf| leaf.key == target) {
                    value.clone_into(&mut leaf.icon);
                }
            }
        }
    }
}

fn icon_picker(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    id: &str,
    picture: &'static rune::Icon,
    chosen: &str,
    name: &str,
) -> El {
    let label = i18n::display_with(
        "side_panel.settings.custom_tabs.dynamic.icon_for_value",
        &[("value", name)],
    );
    let target = id.to_owned();
    menu_button(s, k, layer, format!("nav-icon-{id}"), picture, &label, |menu| {
        icon_menu(menu, chosen, move |s, value| {
            change(s, |layout| set_icon(layout, &target, &value));
        })
    })
}

fn add_folder(s: &mut State) {
    commit_name(s);
    let name = i18n::display("nav_menu.custom_nav.new_folder");
    let id = format!("custom-folder-{}", crate::shell::sync::now_ms());
    s.shell_dialog_input = TextEdit::new(name.clone());
    slice::edit(s, |sh| {
        if let Some(draft) = sh.nav_draft.as_mut() {
            draft.layout.nodes.push(Node::Folder {
                id: id.clone(),
                name,
                name_key: String::new(),
                icon: crate::nav::DEFAULT_FOLDER_ICON.to_owned(),
                items: Vec::new(),
            });
            draft.renaming = Some(id);
        }
    });
}

fn button(k: &Kit, key: &'static str, label: String, press: impl Fn(&mut State) + 'static) -> El {
    Button::new(label).variant(ButtonVariant::Neutral).on_press(press).build(k).key(key)
}

/// Draws the dialog when it is open.
pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if s.ui.open.as_deref() != Some(DIALOG) {
        return;
    }
    let Some(draft) = slice::read(s, |sh| sh.nav_draft.clone()) else { return };
    let (_, boards) = current(s);
    let folders: Vec<(String, String)> = draft
        .layout
        .nodes
        .iter()
        .filter_map(|node| match node {
            Node::Folder { id, name, name_key, .. } => {
                Some((id.clone(), folder_title(name, name_key)))
            }
            Node::Item(_) => None,
        })
        .collect();
    let mut lines = Vec::new();
    for node in &draft.layout.nodes {
        match node {
            Node::Item(leaf) => {
                lines.push(item_line(s, k, layer, leaf, &boards, &folders, false));
            }
            Node::Folder { id, name, name_key, icon: stored, items } => {
                let renaming = draft.renaming.as_deref() == Some(id.as_str());
                let name = folder_title(name, name_key);
                lines.push(folder_line(s, k, layer, id, &name, stored, renaming));
                for leaf in items {
                    lines.push(item_line(s, k, layer, leaf, &boards, &[], true));
                }
            }
        }
    }
    // Everything not pinned, tools included.
    let pinned = draft.layout.keys();
    let others = crate::nav::DEFINITIONS
        .iter()
        .map(|d| d.key.to_owned())
        .chain(boards.iter().map(Dashboard::key))
        .filter(|key| !pinned.contains(key));
    let others: Vec<El> = others
        .map(|key| {
            let name = title(&key, &boards);
            let picture = glyph(&Leaf { key: key.clone(), icon: String::new() }, &boards);
            let target = key.clone();
            let pin = tool(
                k,
                format!("nav-show-{key}"),
                &icons::PIN,
                i18n::display_with(
                    "side_panel.settings.custom_tabs.dynamic.show_value",
                    &[("value", &name)],
                ),
                move |s| change(s, |layout| layout.show(&target)),
            );
            row()
                .key(format!("nav-hidden-{key}"))
                .w_full()
                .h(34.0)
                // As far in as the icon buttons above.
                .pl(7.0)
                .gap(11.0)
                .items_center()
                .child(icon(picture, 14.0).color(k.c.icon_muted))
                .child(text(name).font(k.ty.ui).color(k.c.text_muted).grow(1.0).w(0.0).truncate())
                .child(pin)
        })
        .collect();
    let heading = |key: &str| {
        text(i18n::display(key)).font(k.ty.small_medium).color(k.c.text_faint).pt(10.0).pb(2.0)
    };
    let body = col()
        .w_full()
        .child(heading("nav_menu.custom_nav.visible_items"))
        .children(lines)
        .child(heading("nav_menu.custom_nav.hidden_items"))
        .children(others);
    let footer = row()
        .w_full()
        .gap(8.0)
        .child(button(k, "nav-new-folder", i18n::display("nav_menu.custom_nav.new_folder"), add_folder))
        .child(button(k, "nav-restore", i18n::display("nav_menu.custom_nav.restore_default"), |s| {
            let (_, boards) = current(s);
            change(s, |layout| *layout = Layout::parse(None, &boards));
        }))
        .child(spacer())
        .child(button(k, "nav-cancel", i18n::display("nav_menu.custom_nav.cancel"), close))
        .child(
            Button::new(i18n::display("common.actions.confirm"))
                .variant(ButtonVariant::Contrast)
                .on_press(|s: &mut State| {
                    commit_name(s);
                    if let Some(draft) = slice::read(s, |sh| sh.nav_draft.clone()) {
                        save(s, &draft.layout);
                    }
                    close(s);
                })
                .build(k)
                .key("nav-confirm"),
        );
    Dialog::new(DIALOG, i18n::display("nav_menu.custom_nav.dialog_title"))
        .open(true)
        .description(i18n::display("nav_menu.custom_nav.dialog_description"))
        .width(520.0)
        .fit()
        .child(crate::ui::dialog_body("nav-dialog-list", body).max_h(520.0))
        .footer(footer)
        .on_close(close)
        .build(k, layer);
}
