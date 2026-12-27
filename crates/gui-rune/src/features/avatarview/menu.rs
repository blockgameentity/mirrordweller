//! Wear, favourite, and everything else under More.

use rune::{El, row, spacer};
use rune_kit::{Button, ButtonVariant, Kit, Menu, MenuItem, Spinner};

use super::model::Avatar;
use super::{actions, load};
use crate::features::avatars::{self, Impostor};
use crate::i18n;
use crate::state::State;
use crate::ui::{icons, more_button};

const MENU: &str = "avatarview-more";

struct May {
    manage: bool,
    worn: bool,
    wear: bool,
}

fn may(s: &State, avatar: &Avatar) -> May {
    let manage = !avatar.row.author_id.is_empty() && avatar.row.author_id == s.store.me();
    let worn = avatars::current_avatar(s) == avatar.row.id;
    let blocked = s.features.avatarview.local.blocked;
    May {
        manage,
        worn,
        wear: !blocked && !worn && (avatar.row.release_status != "private" || manage),
    }
}

pub fn bar(s: &State, k: &Kit, layer: &mut Vec<El>, avatar: &Avatar) -> El {
    let may = may(s, avatar);
    let (id, name) = (avatar.row.id.clone(), avatar.row.name.clone());
    let mut bar = row()
        .key("avatar-actions")
        .w_full()
        .gap(6.0)
        .items_center();
    if avatars::is_busy(s, &id) {
        bar = bar.child(Spinner::new().build(k));
    }
    // Where it cannot be worn outright, the fallback is what there is to do.
    let fallback = !may.wear && !may.worn && avatar.has_mobile();
    let label = if may.worn {
        i18n::t("ui.avatars.wearing", "Wearing")
    } else if fallback {
        i18n::display("dialog.avatar.actions.select_fallback")
    } else {
        i18n::t("ui.avatars.wear", "Wear")
    };
    let (wear_id, wear_name) = (id.clone(), name.clone());
    bar = bar.child(
        Button::new(label)
            .variant(ButtonVariant::Contrast)
            .disabled(avatars::is_busy(s, &id) || !(may.wear || fallback))
            .on_press(move |s: &mut State| {
                if fallback {
                    avatars::wear_fallback(s, &wear_id, &wear_name);
                } else {
                    avatars::wear(s, &wear_id);
                }
            })
            .build(k)
            .key("avatar-wear"),
    );
    let kept = load::is_favorite(s, &id);
    bar.child(spacer())
        .child(crate::ui::favorite_button(k, "avatar-favorite", kept, move |s, tx| {
            crate::features::favorites::edit(s, crate::favorites::Kind::Avatar, &id, &name, tx);
        }))
        .child(more(s, k, layer, avatar, &may))
}

fn item(key: &str, label: &str) -> MenuItem {
    MenuItem::new(i18n::display(label)).key(key.to_owned())
}

fn more(s: &State, k: &Kit, layer: &mut Vec<El>, avatar: &Avatar, may: &May) -> El {
    let trigger = more_button(k, "avatar-more", MENU);
    let mut menu = Menu::new(MENU.to_owned())
        .trigger(trigger)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(item("refresh", "common.actions.refresh").icon(&icons::REFRESH_CW).on_select_tx(load::refresh));
    menu = links(menu.separator(), avatar).separator();
    let (id, name) = (avatar.row.id.clone(), avatar.row.name.clone());
    if avatar.has_mobile() {
        let (id, name) = (id.clone(), name.clone());
        menu = menu.item(
            item("fallback", "dialog.avatar.actions.select_fallback").icon(&icons::SHIELD_CHECK)
                .on_select(move |s: &mut State| avatars::wear_fallback(s, &id, &name)),
        );
    }
    if may.manage {
        menu = owner(menu.separator(), avatar);
    }
    // Nobody blocks what they made, but what was blocked can always be undone.
    if (!may.worn && !may.manage) || s.features.avatarview.local.blocked {
        let (id, name) = (id.clone(), name.clone());
        let label = if s.features.avatarview.local.blocked {
            "dialog.avatar.actions.unblock"
        } else {
            "dialog.avatar.actions.block"
        };
        menu = menu.separator().item(
            item("block", label)
                .icon(&icons::BAN)
                .danger(!s.features.avatarview.local.blocked)
                .on_select(move |s: &mut State| actions::ask_block(s, &id, &name)),
        );
    }
    if let Some((size, _)) = &s.features.avatarview.local.cache {
        let open = format!(
            "{} ({})",
            i18n::display("dialog.avatar.actions.open_cache"),
            crate::bytes::megabytes(*size as f64)
        );
        menu = menu
            .separator()
            .item(MenuItem::new(open).icon(&icons::FOLDER_OPEN).key("cache-open").on_select(actions::open_cache))
            .item(
                item("cache-delete", "dialog.avatar.actions.delete_cache_tooltip").icon(&icons::TRASH2)
                    .on_select(actions::delete_cache),
            );
    }
    if may.manage {
        menu = menu.separator().item(
            item("delete", "common.actions.delete").icon(&icons::TRASH2)
                .danger(true)
                .on_select(move |s: &mut State| avatars::delete(s, &id, &name)),
        );
    }
    menu.build(k, layer)
}

fn owner(mut menu: Menu, avatar: &Avatar) -> Menu {
    let id = avatar.row.id.clone();
    let name = avatar.row.name.clone();
    let edit = id.clone();
    menu = menu.item(
        item("details", "dialog.avatar.actions.edit_details").icon(&icons::PENCIL)
            .on_select(move |s: &mut State| avatars::edit_details(s, &edit)),
    );
    let picture = id.clone();
    menu = menu.item(
        item("picture", "dialog.avatar.actions.change_image").icon(&icons::IMAGE)
            .on_select_tx(move |s: &mut State, tx| avatars::change_picture(s, &picture, tx)),
    );
    let content = id.clone();
    menu = menu.item(
        item("content", "dialog.avatar.actions.change_content_tags").icon(&icons::TAGS)
            .on_select(move |s: &mut State| avatars::edit_content_tags(s, &content)),
    );
    let tags = id.clone();
    menu = menu.item(
        item("tags", "dialog.avatar.actions.manage_tags").icon(&icons::TAG)
            .on_select(move |s: &mut State| avatars::manage_tags(s, &tags)),
    );
    let public = avatar.row.release_status == "public";
    let (release, release_name) = (id.clone(), name.clone());
    let label = if public {
        "dialog.avatar.actions.make_private"
    } else {
        "dialog.avatar.actions.make_public"
    };
    menu = menu.item(item("release", label).icon(if public { &icons::LOCK } else { &icons::GLOBE }).on_select(move |s: &mut State| {
        avatars::set_release(s, &release, &release_name, !public);
    }));
    if let Some(url) = avatar.download_url() {
        menu = menu.item(
            item("download", "dialog.avatar.actions.download_package").icon(&icons::DOWNLOAD)
                .on_select_tx(move |s: &mut State, tx| actions::open_url(s, tx, &url)),
        );
    }
    let impostor = |menu: Menu, key: &str, label: &str, what: Impostor| {
        let (id, name) = (id.clone(), name.clone());
        menu.item(
            item(key, label)
                .icon(if what == Impostor::Delete { &icons::TRASH2 } else { &icons::SPARKLES })
                .on_select(move |s: &mut State| avatars::impostor(s, &id, &name, what)),
        )
    };
    if avatar.impostor().is_some() {
        menu = impostor(
            menu,
            "regenerate",
            "dialog.avatar.actions.regenerate_impostor",
            Impostor::Regenerate,
        );
        impostor(menu, "unimpostor", "dialog.avatar.actions.delete_impostor", Impostor::Delete)
    } else {
        impostor(menu, "impostor", "dialog.avatar.actions.create_impostor", Impostor::Create)
    }
}

/// Its ID and its addresses.
fn links(menu: Menu, avatar: &Avatar) -> Menu {
    let id = avatar.row.id.clone();
    let url = crate::vrchatweburls::avatar_url(&id);
    let copy = |key: &str, label: &str, words: String| {
        item(key, label).on_select_tx(move |s: &mut State, tx| {
            s.ui.open = None;
            actions::copy(s, tx, &words, "common.actions.copied");
        })
    };
    let mut menu = menu;
    if avatar.row.release_status == "public" {
        let address = crate::vrcxdeeplinks::avatar_deep_link(&id);
        menu = menu.item(copy("copy-vrcx", "dialog.avatar.info.copy_vrcx_url", address).icon(&icons::SHARE2));
    }
    if !url.is_empty() {
        let open = url.clone();
        menu = menu.item(copy("copy-url", "message.external_link.copy_link", url).icon(&icons::LINK)).item(
            item("website", "common.actions.view_on_website").icon(&icons::EXTERNAL_LINK).on_select_tx(move |s: &mut State, tx| {
                s.ui.open = None;
                actions::open_url(s, tx, &open);
            }),
        );
    }
    menu.item(copy("copy-id", "dialog.avatar.info.copy_id", id).icon(&icons::COPY))
}
