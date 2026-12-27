//! The "More" menu of one avatar, also opened by a right click.

use rune::{El, PointerPress, Tx, el};
use rune_kit::{IconButton, IconButtonVariant, Kit, Menu, MenuItem, context_menu};

use super::model::Row;
use super::{actions, editor, filters, picture};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const MENU: &str = "my-avatar-menu";

/// The button that opens the menu for `id` where it was pressed.
pub fn more(k: &Kit, id: &str, key: String) -> El {
    let target = id.to_owned();
    let label = i18n::display("view.my_avatars.action.open_avatar_actions");
    IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(label)
        .on_press_tx(move |s: &mut State, tx: &mut Tx| {
            let at = tx.press_point().map_or_else(filters::fallback_point, |point| point.window());
            open(s, &target, at);
        })
        .build(k)
        .key(key)
}

pub fn open(s: &mut State, id: &str, at: PointerPress) {
    s.features.avatars.menu = Some((id.to_owned(), at));
}

fn item(
    key: &'static str,
    label: String,
    act: impl Fn(&mut State, &mut Tx) + 'static,
) -> MenuItem {
    MenuItem::new(label).key(key).on_select_tx(move |s: &mut State, tx| {
        s.features.avatars.menu = None;
        act(s, tx);
    })
}

pub fn context(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let (id, at) = s.features.avatars.menu.as_ref()?;
    let row = super::row(s, id)?;
    let menu = context_menu(MENU, el().key("my-avatar-menu-anchor"), Some(*at))
        .open(true)
        .on_close(|s: &mut State| s.features.avatars.menu = None);
    Some(entries(s, menu, row).build(k, layer))
}

fn entries(s: &State, menu: Menu, row: &Row) -> Menu {
    let busy = s.features.avatars.busy.contains(&row.id);
    let worn = super::current_avatar(s) == row.id;
    let name = if row.name.is_empty() {
        i18n::display("view.my_avatars.label.untitled_avatar")
    } else {
        row.name.clone()
    };
    let id = row.id.clone();
    let (details_id, details_name) = (id.clone(), name.clone());
    let wear_id = id.clone();
    let mut menu = menu
        .group_label(name.clone())
        .item(item("details", i18n::t("ui.avatars.view_avatar", "View avatar"), move |s, tx| {
            crate::shell::inspect(s, Kind::Avatar, &details_id, &details_name, tx);
        }).icon(&icons::PERSON_STANDING))
        .item(
            item("wear", i18n::t("ui.avatars.wear", "Wear"), move |s, _| {
                actions::wear(s, &wear_id);
            }).icon(&icons::SHIRT)
            .disabled(busy || worn),
        );
    if row.licensed {
        return menu;
    }
    let edit = |key: &'static str, label: &str, icon: &'static rune::Icon, act: fn(&mut State, &str, &mut Tx)| {
        let id = id.clone();
        item(key, i18n::display(label), move |s, tx| act(s, &id, tx)).icon(icon).disabled(busy)
    };
    menu = menu
        .separator()
        .item(edit("tags", "dialog.avatar.actions.manage_tags", &icons::TAG, |s, id, _| {
            editor::manage_tags(s, id);
        }))
        .item(edit("edit", "dialog.avatar.actions.edit_details", &icons::PENCIL, |s, id, _| {
            editor::edit_details(s, id);
        }))
        .item(edit("content", "dialog.avatar.actions.change_content_tags", &icons::TAGS, |s, id, _| {
            editor::edit_content_tags(s, id);
        }))
        .item(edit("picture", "dialog.avatar.actions.change_image", &icons::IMAGE, |s, id, tx| {
            picture::pick(s, id, tx);
        }))
        .separator();
    let public = row.is_public();
    let (release_id, release_name) = (id.clone(), name.clone());
    let label = if public {
        "dialog.avatar.actions.make_private"
    } else {
        "dialog.avatar.actions.make_public"
    };
    let (impostor_id, impostor_name) = (id.clone(), name.clone());
    menu = menu
        .item(
            item("release", i18n::display(label), move |s, _| {
                actions::set_release(s, &release_id, &release_name, !public);
            }).icon(if public { &icons::LOCK } else { &icons::GLOBE })
            .disabled(busy),
        )
        .item(
            item("impostor", i18n::display("dialog.avatar.actions.create_impostor"), move |s, _| {
                actions::impostor(s, &impostor_id, &impostor_name, actions::Impostor::Create);
            }).icon(&icons::SPARKLES)
            .disabled(busy),
        );
    menu.separator().item(
        item("delete", i18n::display("common.actions.delete"), move |s, _| {
            actions::delete(s, &id, &name);
        }).icon(&icons::TRASH2)
        .danger(true)
        .disabled(busy),
    )
}
