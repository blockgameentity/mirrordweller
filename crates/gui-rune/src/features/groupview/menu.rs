//! The header's menus: membership settings, saved-group collections and the
//! rest.

use rune::{El, Tx};
use rune_kit::{Kit, Menu, MenuItem};
use serde_json::json;

use super::editor::{self, Open};
use super::model::{Standing, can, can_any, str_of};
use super::{actions, head, load};
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::icons;

/// One of the user's local groups of saved groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub groups: Vec<String>,
}

pub fn load_collections(s: &mut State) {
    s.backend.blocking(
        "saved_group_favorites_snapshot",
        |host| host.local_data().saved_group_favorites_snapshot(),
        |s, result, _| {
            let snapshot = match result {
                Ok(snapshot) => serde_json::to_value(snapshot).unwrap_or_default(),
                Err(error) => return s.ui.toasts.error(error),
            };
            let all = snapshot["collections"].as_array().into_iter().flatten();
            s.features.groupview.collections = all
                .map(|item| Collection {
                    id: str_of(item, "id").to_owned(),
                    name: str_of(item, "name").to_owned(),
                    groups: super::model::strings(&item["groupIds"]),
                })
                .collect();
        },
    );
}

fn save_to(s: &mut State, collection_id: String) {
    let input = json!({ "collectionId": collection_id, "groupId": s.features.groupview.id });
    s.backend.blocking(
        "saved_group_favorite_add",
        move |host| {
            let input = serde_json::from_value(input).map_err(|error| error.to_string())?;
            host.local_data().saved_group_favorite_add(input).map(drop).map_err(|e| e.to_string())
        },
        saved,
    );
}

fn remove_saved(s: &mut State) {
    let input = json!({ "groupId": s.features.groupview.id });
    s.backend.blocking(
        "saved_group_favorite_remove",
        move |host| {
            let input = serde_json::from_value(input).map_err(|error| error.to_string())?;
            host.local_data().saved_group_favorite_remove(input).map(drop).map_err(|e| e.to_string())
        },
        saved,
    );
}

pub fn create_collection(s: &mut State, name: &str) {
    let name = name.trim().to_owned();
    if name.is_empty() {
        return;
    }
    editor::close(s);
    let group_id = s.features.groupview.id.clone();
    let input = json!({ "name": name });
    s.backend.blocking(
        "saved_group_collection_create",
        move |host| {
            let input = serde_json::from_value(input).map_err(|error| error.to_string())?;
            let local = host.local_data();
            let made = local.saved_group_collection_create(input).map_err(|e| e.to_string())?;
            let made = serde_json::to_value(made).map_err(|error| error.to_string())?;
            let id = made["id"].as_str().or_else(|| made["collection"]["id"].as_str());
            let add = json!({ "collectionId": id, "groupId": group_id });
            let add = serde_json::from_value(add).map_err(|error| error.to_string())?;
            local.saved_group_favorite_add(add).map(drop).map_err(|e| e.to_string())
        },
        saved,
    );
}

fn saved(s: &mut State, result: Result<(), String>, _: &mut Tx) {
    if let Err(error) = result {
        s.ui.toasts.error(error);
    }
    load_collections(s);
}

/// An icon that opens the menu; `label` is its name and tooltip.
fn trigger(k: &Kit, key: &str, label: &str, icon: &'static rune::Icon) -> El {
    let name = key.to_owned();
    crate::ui::icon_button(k, format!("{key}-button"), icon, label, false, move |s, _| s.ui.toggle(&name))
}

fn menu(s: &State, k: &Kit, key: &str, label: &str, icon: &'static rune::Icon) -> Menu {
    Menu::new(key.to_owned())
        .trigger(trigger(k, key, label, icon))
        .open(s.ui.is_open(key))
        .on_close(|s: &mut State| s.ui.open = None)
}

/// A menu row that closes the menu and then acts.
pub fn item(label: &str, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label.to_owned()).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        act(s, tx);
    })
}

pub fn favorite(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let gv = &s.features.groupview;
    let holder = gv.collections.iter().find(|c| c.groups.contains(&gv.id));
    let label = holder.map_or_else(
        || i18n::display("saved_group_favorites.toggle"),
        |collection| collection.name.clone(),
    );
    let icon = if holder.is_some() { &icons::STAR } else { &icons::BOOKMARK };
    let mut menu = menu(s, k, "group-favorite", &label, icon);
    if holder.is_some() {
        menu = menu.item(item(&i18n::display("saved_group_favorites.remove"), |s, _| remove_saved(s)).icon(&icons::STAR_OFF));
        menu = menu.separator();
    }
    menu = menu.group_label(i18n::display("saved_group_favorites.choose_collection"));
    for collection in &gv.collections {
        let id = collection.id.clone();
        let on = collection.groups.contains(&gv.id);
        menu = menu.item(item(&collection.name, move |s, _| save_to(s, id.clone())).checked(on));
    }
    menu.separator()
        .item(item(&i18n::display("saved_group_favorites.new_collection"), |s, _| {
            editor::open(s, Open::Collection);
        }).icon(&icons::PLUS))
        .build(k, layer)
}

pub fn settings(s: &State, k: &Kit, layer: &mut Vec<El>, standing: &Standing) -> El {
    let subscribed = standing.subscribed;
    let mut menu = menu(s, k, "group-settings", &i18n::display("common.settings"), &icons::BELL).item(
        item(&i18n::t("ui.groupview.announcements", "Announcement notifications"), move |s, _| {
            actions::set_subscribed(s, !subscribed);
        })
        .checked(subscribed),
    );
    if str_of(&s.features.groupview.profile, "privacy") == "default" {
        menu = menu
            .separator()
            .group_label(i18n::t("ui.groupview.visibility", "Who sees your membership"));
        for (value, label) in [
            ("visible", i18n::t("ui.groupview.visibility_visible", "Everyone")),
            ("friends", i18n::t("ui.groupview.visibility_friends", "Friends")),
            ("hidden", i18n::t("ui.groupview.visibility_hidden", "Hidden")),
        ] {
            let on = standing.visibility == value;
            menu = menu.item(item(&label, move |s, _| actions::set_visibility(s, value)).checked(on));
        }
    }
    menu.build(k, layer)
}

pub fn more(s: &State, k: &Kit, layer: &mut Vec<El>, standing: &Standing) -> El {
    let group = &s.features.groupview.profile;
    let url = head::web_url(group);
    let id = str_of(group, "id").to_owned();
    let (share, open, copy) = (url.clone(), url, id);
    let mut menu = menu(s, k, "group-more", &i18n::display("accessibility.more"), &icons::ELLIPSIS)
        .item(item(&i18n::display("common.actions.refresh"), |s, _| {
            load::profile(s);
            s.ui.toasts.info(i18n::display("dialog.group.success.group_refreshed"));
        }).icon(&icons::REFRESH_CW))
        .item(item(&i18n::display("message.external_link.copy_link"), move |s, tx| {
            actions::copy(s, tx, &share);
        }).icon(&icons::LINK))
        .item(item(&i18n::display("common.actions.view_on_website"), move |s, tx| {
            actions::open_link(s, tx, &open);
        }).icon(&icons::EXTERNAL_LINK))
        .item(item(&i18n::display("dialog.user.info.copy_id"), move |s, tx| {
            actions::copy(s, tx, &copy);
        }).icon(&icons::COPY));
    if standing.member {
        menu = menu.separator();
        if standing.owner || can(group, "group-data-manage") {
            menu = menu
                .item(item(&i18n::t("ui.groupview.edit_profile", "Edit profile"), |s, _| {
                    super::profile_form::open(s);
                }).icon(&icons::PENCIL))
                .item(item(&i18n::t("ui.groupview.edit_media", "Change banner and icon"), |s, _| {
                    super::profile_form::open_media(s);
                }).icon(&icons::IMAGE));
        }
        if standing.owner || can(group, "group-invites-manage") {
            menu = menu.item(item(&i18n::t("ui.groupview.invite", "Invite to group"), |s, _| {
                actions::invite_prompt(s);
            }).icon(&icons::USER_PLUS));
        }
        if standing.owner || can(group, "group-announcement-manage") {
            menu = menu.item(item(&i18n::t("ui.groupview.create_post", "Create post"), |s, _| {
                super::post_form::open(s, None);
            }).icon(&icons::MESSAGE_SQUARE_TEXT));
        }
        if standing.owner || can(group, "group-calendar-manage") {
            menu = menu.item(item(&i18n::t("ui.groupview.create_event", "Create event"), |s, _| {
                super::event_form::open(s, None);
            }).icon(&icons::CALENDAR));
        }
        let manage = can_any(group, &["group-roles-manage", "group-default-role-manage"]);
        let roles = if manage {
            i18n::t("ui.groupview.manage_roles", "Manage roles")
        } else {
            i18n::display("dialog.group_roles.view_header")
        };
        menu = menu.item(item(&roles, |s, _| super::roles::open(s)).icon(&icons::SHIELD));
        if can_any(
            group,
            &[
                "group-members-manage",
                "group-members-remove",
                "group-bans-manage",
                "group-roles-assign",
                "group-invites-manage",
                "group-audit-view",
            ],
        ) {
            menu = menu.item(item(&i18n::t("ui.groupview.moderation", "Moderation tools"), |s, tx| {
                crate::shell::go(s, Route::GroupModeration, tx);
            }).icon(&icons::SHIELD_USER));
        }
    }
    if standing.can_leave() {
        let label = i18n::display("dialog.group.modal.leave");
        menu = menu.separator().item(item(&label, actions::leave).icon(&icons::LOG_OUT).danger(true));
    }
    let blocked = standing.status == "userblocked";
    if standing.can_delete(group) {
        menu = menu.separator().item(
            item(&i18n::t("ui.groupview.delete_group", "Delete group"), actions::delete).icon(&icons::TRASH2).danger(true),
        );
    } else if !standing.member {
        let label = if blocked {
            i18n::t("ui.groupview.unblock_group", "Unblock group")
        } else {
            i18n::t("ui.groupview.block_group", "Block group")
        };
        menu = menu
            .separator()
            .item(item(&label, move |s, _| actions::block(s, !blocked)).icon(&icons::BAN).danger(!blocked));
    }
    menu.build(k, layer)
}
