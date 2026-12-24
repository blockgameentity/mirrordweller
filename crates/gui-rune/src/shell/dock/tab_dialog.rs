//! The dialog that arranges the dock's tabs: order, visibility, names, icons and
//! which favourite groups a collection holds.

use rune::{El, TextEdit, col, el, icon, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, IconButton, IconButtonVariant, Kit};
use rune_kit::{Switch, TextInput};

use super::facts;
use super::model::FavoriteSet;
use super::tabs::{label, save_layout};
use crate::i18n;
use crate::shell::nav::{icon_menu, menu_button};
use crate::shell::slice;
use crate::sidepanel::{SystemTab, TabItem};
use crate::state::State;
use crate::ui::{icon_table, icons};

const DIALOG: &str = "shell-tabs";

pub fn open(s: &mut State) {
    let layout = s.side_panel_layout.clone();
    slice::edit(s, |sh| {
        sh.tabs_draft = Some(layout);
        sh.renaming = None;
        sh.submenu = None;
    });
    s.ui.open = Some(DIALOG.into());
}

fn close(s: &mut State) {
    slice::edit(s, |sh| {
        sh.tabs_draft = None;
        sh.renaming = None;
        sh.submenu = None;
    });
    s.ui.open = None;
}

fn change(s: &mut State, f: impl FnOnce(&mut Vec<TabItem>)) {
    slice::edit(s, |sh| {
        if let Some(draft) = sh.tabs_draft.as_mut() {
            f(draft);
        }
    });
}

/// Takes the name being typed into the tab it belongs to.
fn commit_name(s: &mut State) {
    let typed = s.shell_dialog_input.text.trim().to_owned();
    let Some(id) = slice::edit(s, |sh| sh.renaming.take()) else { return };
    if typed.is_empty() {
        return;
    }
    change(s, |draft| {
        for item in draft.iter_mut().filter(|it| it.id() == id) {
            if let TabItem::FavoriteCollection { name, .. } | TabItem::WorldRooms { name, .. } = item
            {
                name.clone_from(&typed);
            }
        }
    });
}

fn icon_button(glyph: &'static rune::Icon, label: &str, disabled: bool) -> IconButton {
    IconButton::new(glyph)
        .variant(IconButtonVariant::GhostMuted)
        .label(label)
        .help(label)
        .disabled(disabled)
}

fn arrow(k: &Kit, id: &str, up: bool, disabled: bool) -> El {
    let (glyph, key, words) = if up {
        (&icons::ARROW_UP, "up", "side_panel.settings.custom_tabs.move_up")
    } else {
        (&icons::ARROW_DOWN, "down", "side_panel.settings.custom_tabs.move_down")
    };
    let id = id.to_owned();
    let key = format!("tab-{key}-{id}");
    icon_button(glyph, &i18n::display(words), disabled)
        .on_press(move |s: &mut State| {
            change(s, |draft| {
                let Some(at) = draft.iter().position(|it| it.id() == id) else { return };
                let to = if up { at.checked_sub(1) } else { Some(at + 1) };
                if let Some(to) = to.filter(|to| *to < draft.len()) {
                    draft.swap(at, to);
                }
            });
        })
        .build(k)
        .key(key)
}

fn icon_picker(s: &State, k: &Kit, layer: &mut Vec<El>, item: &TabItem) -> El {
    let id = item.id().to_owned();
    let words = i18n::display_with(
        "side_panel.settings.custom_tabs.dynamic.icon_for_value",
        &[("value", &label(item))],
    );
    let picture = icon_table::by_name(item.icon());
    menu_button(s, k, layer, format!("tab-icon-{id}"), picture, &words, |menu| {
        icon_menu(menu, item.icon(), move |s, value| {
            change(s, |draft| {
                for item in draft.iter_mut().filter(|it| it.id() == id) {
                    if let TabItem::System { icon, .. } | TabItem::FavoriteCollection { icon, .. } =
                        item
                    {
                        icon.clone_from(&value);
                    }
                }
            });
        })
    })
}

/// Which favourite groups a collection tab gathers.
fn sources(k: &Kit, id: &str, chosen: &[String], sets: &[FavoriteSet]) -> El {
    let mut list = col().w_full().pl(36.0).pb(6.0).gap(4.0);
    if sets.is_empty() {
        return list.child(
            text(i18n::display("side_panel.settings.custom_tabs.no_favorite_groups"))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }
    for set in sets {
        let (tab, key) = (id.to_owned(), set.key.clone());
        let checked = chosen.contains(&set.key);
        list = list.child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    Checkbox::new(checked)
                        .label(set.label.clone())
                        .on_toggle(move |s: &mut State| {
                            change(s, |draft| {
                                for item in draft.iter_mut().filter(|it| it.id() == tab) {
                                    let TabItem::FavoriteCollection { source_group_keys, .. } = item
                                    else {
                                        continue;
                                    };
                                    match source_group_keys.iter().position(|k| *k == key) {
                                        Some(at) => {
                                            source_group_keys.remove(at);
                                        }
                                        None => source_group_keys.push(key.clone()),
                                    }
                                }
                            });
                        })
                        .build(k)
                        .key(format!("source-{id}-{}", set.key)),
                )
                .child(text(set.label.clone()).font(k.ty.ui).color(k.c.text_base).truncate()),
        );
    }
    list
}

fn line(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    item: &TabItem,
    first: bool,
    last: bool,
    sets: &[FavoriteSet],
) -> El {
    let id = item.id().to_owned();
    let system = matches!(item, TabItem::System { .. });
    let friends = id == SystemTab::Friends.key();
    let renaming = slice::read(s, |sh| sh.renaming.as_deref() == Some(id.as_str()));
    let face = if matches!(item, TabItem::WorldRooms { .. }) {
        el().size(28.0, 28.0).center().child(icon(&icons::DOOR_OPEN, 14.0).color(k.c.icon_muted))
    } else {
        icon_picker(s, k, layer, item)
    };
    let name = if renaming {
        TextInput::new(&s.shell_dialog_input)
            .label(i18n::display("side_panel.settings.custom_tabs.tab_name"))
            .width(None)
            .on_edit(slice::dialog_input as fn(&mut State) -> &mut TextEdit)
            .on_submit(|s: &mut State, _tx| commit_name(s))
            .build(k)
            .key(format!("tab-name-{id}"))
            .grow(1.0)
    } else {
        let (rename, current) = (id.clone(), label(item));
        let mut words = row()
            .key(format!("tab-label-{id}"))
            .grow(1.0)
            .w(0.0)
            .h(28.0)
            .gap(6.0)
            .items_center()
            .child(text(current.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate());
        if !system {
            words = words.child(
                icon_button(
                    &icons::PENCIL,
                    &i18n::display("side_panel.settings.custom_tabs.tab_name"),
                    false,
                )
                .on_press(move |s: &mut State| {
                    commit_name(s);
                    s.shell_dialog_input = TextEdit::new(current.clone());
                    slice::edit(s, |sh| sh.renaming = Some(rename.clone()));
                })
                .build(k)
                .key(format!("tab-rename-{id}")),
            );
        }
        words
    };
    let shown = item.id().to_owned();
    let visible = Switch::new(item.visible())
        .label(i18n::display_with(
            if item.visible() {
                "side_panel.settings.custom_tabs.dynamic.hide_value"
            } else {
                "side_panel.settings.custom_tabs.dynamic.show_value"
            },
            &[("value", &label(item))],
        ))
        .disabled(friends)
        .on_toggle(move |s: &mut State| {
            change(s, |draft| {
                for item in draft.iter_mut().filter(|it| it.id() == shown) {
                    item.set_visible(!item.visible());
                }
            });
        })
        .build(k)
        .key(format!("tab-visible-{id}"));
    let remove = (!system).then(|| {
        let gone = id.clone();
        icon_button(
            &icons::TRASH2,
            &i18n::display("side_panel.settings.custom_tabs.delete_tab"),
            false,
        )
        .on_press(move |s: &mut State| change(s, |draft| draft.retain(|it| it.id() != gone)))
        .build(k)
        .key(format!("tab-delete-{id}"))
    });
    let head = row()
        .w_full()
        .h(34.0)
        .gap(6.0)
        .items_center()
        .child(face)
        .child(name)
        .child(arrow(k, &id, true, first))
        .child(arrow(k, &id, false, last))
        .children(remove)
        .child(visible);
    let below = match item {
        TabItem::FavoriteCollection { source_group_keys, .. } => {
            Some(sources(k, &id, source_group_keys, sets))
        }
        _ => None,
    };
    col().key(format!("tab-line-{id}")).w_full().child(head).children(below)
}

/// Draws the dialog when it is open.
pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if s.ui.open.as_deref() != Some(DIALOG) {
        return;
    }
    let Some(draft) = slice::read(s, |sh| sh.tabs_draft.clone()) else { return };
    let sets = facts::favorite_sets(s);
    let count = draft.len();
    let lines: Vec<El> = draft
        .iter()
        .enumerate()
        .map(|(i, item)| line(s, k, layer, item, i == 0, i + 1 == count, &sets))
        .collect();
    let add = Button::new(i18n::display("side_panel.settings.custom_tabs.add_favorite_tab"))
        .variant(ButtonVariant::Neutral)
        .icon(&icons::PLUS)
        .on_press(|s: &mut State| {
            let name = i18n::display("side_panel.settings.custom_tabs.favorite_collection_default");
            change(s, |draft| {
                let tab = crate::sidepanel::create_favorite_collection(draft, &name);
                draft.push(tab);
            });
        })
        .build(k)
        .key("tabs-add");
    let reset = Button::new(i18n::display("common.actions.reset"))
        .variant(ButtonVariant::Neutral)
        .on_press(|s: &mut State| {
            slice::edit(s, |sh| {
                sh.renaming = None;
                sh.tabs_draft = Some(crate::sidepanel::default_layout());
            });
        })
        .build(k)
        .key("tabs-reset");
    let cancel = Button::new(i18n::display("common.actions.cancel"))
        .variant(ButtonVariant::Neutral)
        .on_press(close)
        .build(k)
        .key("tabs-cancel");
    let save = Button::new(i18n::display("common.actions.save"))
        .variant(ButtonVariant::Contrast)
        .on_press(|s: &mut State| {
            commit_name(s);
            if let Some(draft) = slice::read(s, |sh| sh.tabs_draft.clone()) {
                save_layout(s, &draft);
            }
            close(s);
        })
        .build(k)
        .key("tabs-save");
    Dialog::new(DIALOG, i18n::display("side_panel.settings.custom_tabs.title"))
        .open(true)
        .description(i18n::display("side_panel.settings.custom_tabs.subtitle"))
        .width(480.0)
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(col().w_full().gap(2.0).children(lines))
                .child(row().child(add))
                .child(row().w_full().gap(8.0).child(reset).child(spacer()).child(cancel).child(save)),
        )
        .on_close(close)
        .build(k, layer);
}
