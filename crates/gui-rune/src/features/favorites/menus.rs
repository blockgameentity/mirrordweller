//! What can be done to one favorite, from its row, its card or a right click.

use rune::{El, Tx};
use rune_kit::{context_menu, Kit, Menu, MenuItem};

use super::items::Item;
use super::model::Src;
use crate::entitydialog::Kind as Entity;
use crate::favorites::Kind;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::icons;
use crate::ui::Confirm;
use crate::{vrchatweburls, vrcxdeeplinks};

#[must_use]
pub fn entity(kind: Kind) -> Entity {
    match kind {
        Kind::Friend => Entity::User,
        Kind::World => Entity::World,
        Kind::Avatar => Entity::Avatar,
    }
}

pub fn open(s: &mut State, kind: Kind, id: &str, title: &str, tx: &mut Tx) {
    crate::shell::inspect(s, entity(kind), id, title, tx);
}

pub(super) fn item(
    menu: Menu,
    icon: &'static rune::Icon,
    label: String,
    danger: bool,
    act: impl Fn(&mut State, &mut Tx) + 'static,
) -> Menu {
    menu.item(MenuItem::new(label).icon(icon).danger(danger).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        for page in &mut s.features.favorites.pages {
            page.menu = None;
        }
        act(s, tx);
    }))
}

pub(super) fn say(key: &str) -> String {
    i18n::display(key)
}

/// Whether `location` is an instance someone can go to.
#[must_use]
pub fn joinable(location: &str) -> bool {
    let parsed = parse_location(location);
    parsed.is_real_instance && !parsed.world_id.is_empty()
}

pub(super) fn web(menu: Menu, url: String) -> Menu {
    item(menu, &icons::EXTERNAL_LINK, say("common.actions.view_on_website"), false, move |s, tx| {
        if tx.open_url(&url).is_err() {
            s.ui.toasts.error(url.clone());
        }
    })
}

fn copy(menu: Menu, label: String, text: String, said: &'static str) -> Menu {
    item(menu, &icons::COPY, label, false, move |s, tx| {
        tx.copy(text.clone());
        s.ui.toasts.success(say(said));
    })
}

fn new_instance_entries(mut menu: Menu, s: &State, it: &Item) -> Menu {
    let follow_up = if s.store.connection.game_running {
        "dialog.world.actions.new_instance_and_open_ingame"
    } else {
        "dialog.world.actions.new_instance_and_self_invite"
    };
    for (icon, key, self_invite) in [
        (&icons::PLUS, "dialog.world.actions.new_instance", false),
        (&icons::LOG_IN, follow_up, true),
    ] {
        let (id, name) = (it.id.clone(), it.title.clone());
        menu = item(menu, icon, say(key), false, move |s, tx| {
            crate::features::worldview::new_instance(s, &id, &name, self_invite, tx);
        });
    }
    menu
}

fn world_entries(mut menu: Menu, s: &State, it: &Item) -> Menu {
    if !it.unavailable && !it.deleted {
        menu = new_instance_entries(menu, s, it);
    }
    menu = web(menu, vrchatweburls::world_url(&it.id));
    let link = vrcxdeeplinks::world_deep_link(&it.id);
    if !link.is_empty() {
        let text = i18n::display_with(
            "dialog.world.info.vrcx_share_text",
            &[("name", &it.title), ("url", &link)],
        );
        let id = it.id.clone();
        menu = item(menu, &icons::SHARE2, say("dialog.world.info.copy_vrcx_url"), false, move |s, tx| {
            tx.copy(text.clone());
            s.ui.toasts.success(say("ui.favorites.link_copied"));
            let id = id.clone();
            s.backend.send("app__world_open_register", move |host| async move {
                host.register_world_open_share(id).await;
                Ok::<_, String>(())
            });
        });
    }
    if it.unavailable || it.deleted {
        let label = say("dialog.world.info.copy_id");
        menu = copy(menu, label, it.id.clone(), "message.world.id_copied");
    }
    menu
}

fn avatar_entries(mut menu: Menu, s: &State, it: &Item) -> Menu {
    let current = current_avatar(s) == it.id;
    let id = it.id.clone();
    let label = if current {
        say("dialog.avatar.actions.current_avatar")
    } else {
        say("dialog.avatar.actions.select")
    };
    if !current && !it.unavailable {
        menu = item(menu, &icons::SHIRT, label, false, move |s, _| select_avatar(s, id.clone()));
    }
    menu = web(menu, vrchatweburls::avatar_url(&it.id));
    let link = vrcxdeeplinks::avatar_deep_link(&it.id);
    if !link.is_empty() && !it.private && !it.unavailable {
        let text = i18n::display_with(
            "dialog.avatar.info.vrcx_share_text",
            &[("name", &it.title), ("url", &link)],
        );
        let label = say("dialog.avatar.info.copy_vrcx_url");
        menu = copy(menu, label, text, "ui.favorites.link_copied");
    }
    if it.unavailable || it.deleted {
        let label = say("dialog.avatar.info.copy_id");
        menu = copy(menu, label, it.id.clone(), "ui.favorites.id_copied");
    }
    menu
}

#[must_use]
pub fn current_avatar(s: &State) -> String {
    s.store
        .session
        .as_ref()
        .and_then(|session| session.user["currentAvatar"].as_str())
        .unwrap_or_default()
        .to_owned()
}

fn select_avatar(s: &mut State, id: String) {
    s.backend.call(
        "app__avatar_select",
        move |host| async move {
            let outcome = host.avatars().select(id).await.map_err(|error| error.to_string())?;
            super::host::answer(Ok::<_, String>(outcome.response)).map(|_| ())
        },
        |s, result: Result<(), String>, _| match result {
            Ok(()) => s.ui.toasts.success(say("view.favorite.success.avatar_selected")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn ask_remove(s: &mut State, kind: Kind, it: &Item) {
    let (title, action) = if it.src == Src::Local {
        ("view.favorites.modal.remove_local_favorite", "common.actions.delete")
    } else {
        ("view.favorites.modal.remove_vrchat_favorite", "view.favorite.action.remove_favorite")
    };
    let detail = i18n::display_with(
        "view.favorites.dynamic.remove_value_from_value",
        &[("value", &it.title), ("value2", &it.group_label)],
    );
    let it = it.clone();
    s.ui.confirm = Some(
        Confirm::new(say(title), detail, say(action), move |s: &mut State, _| {
            remove(s, kind, &it);
        })
        .danger(),
    );
}

fn remove(s: &mut State, kind: Kind, it: &Item) {
    if it.src == Src::Local {
        let group_id = it.group_key.parse().unwrap_or_default();
        super::ops::set_local(s, kind, it.id.clone(), group_id, false);
        return;
    }
    let group = super::model::remote_groups(s, kind)
        .into_iter()
        .find(|group| group.key == it.group_key)
        .unwrap_or_default();
    super::ops::change_remote(s, kind, it.id.clone(), Some(group), None, |_, _| {});
}

/// The entries for `it`.
#[must_use]
pub fn fill(mut menu: Menu, s: &State, kind: Kind, it: &Item) -> Menu {
    let (id, title) = (it.id.clone(), it.title.clone());
    let (icon, label) = match kind {
        Kind::Friend => (&icons::USER, say("common.actions.view_profile")),
        Kind::World => (&icons::GLOBE, i18n::t("ui.dock.view_world", "View world")),
        Kind::Avatar => (&icons::PERSON_STANDING, i18n::t("ui.avatars.view_avatar", "View avatar")),
    };
    menu = item(menu, icon, label, false, move |s, tx| {
        open(s, kind, &id, &title, tx);
    });
    menu = match kind {
        Kind::Friend => super::friend::entries(menu, s, it),
        Kind::World => world_entries(menu, s, it),
        Kind::Avatar => avatar_entries(menu, s, it),
    };
    let (id, title) = (it.id.clone(), it.title.clone());
    if super::order::can_move_selection(s, kind) && it.src == Src::Local {
        menu = move_entries(menu, s, kind, it);
    }
    let label = i18n::t("ui.favorites.edit_groups", "Favorite groups\u{2026}");
    menu = item(menu, &icons::STAR, label, false, move |s, tx| super::edit(s, kind, &id, &title, tx));
    if it.src == Src::History {
        return menu;
    }
    let label = if it.src == Src::Local && kind != Kind::Friend {
        say("common.actions.delete")
    } else {
        say("view.favorite.action.remove_favorite")
    };
    let gone = it.clone();
    item(menu.separator(), &icons::TRASH2, label, true, move |s, _| ask_remove(s, kind, &gone))
}

/// The right-click menu of the item under the pointer.
pub fn context(s: &State, k: &Kit, layer: &mut Vec<El>, kind: Kind, items: &[Item]) -> El {
    let page = &s.features.favorites.pages[kind as usize];
    let press = page.menu.as_ref().map(|(_, press)| *press);
    let found = page
        .menu
        .as_ref()
        .and_then(|(key, _)| items.iter().find(|item| &item.key == key));
    let anchor = rune::el().key("favorite-menu-anchor");
    let mut menu = context_menu("favorite-item", anchor, press.filter(|_| found.is_some()))
        .on_close(move |s: &mut State| {
            s.features.favorites.pages[kind as usize].menu = None;
        });
    if let Some(found) = found {
        menu = fill(menu, s, kind, found);
    }
    menu.build(k, layer)
}


/// The keyboard's and the mouse's other way to what dragging does.
fn move_entries(mut menu: Menu, s: &State, kind: Kind, it: &Item) -> Menu {
    let items = super::page::visible(s, kind);
    let Some(at) = items.iter().position(|item| item.key == it.key) else { return menu };
    let last = items.len().saturating_sub(1);
    let places = [
        (&icons::CHEVRON_UP, say("view.favorite.order.move_to_top"), 0),
        (&icons::ARROW_UP, i18n::display("side_panel.settings.custom_tabs.move_up"), at.saturating_sub(1)),
        (&icons::ARROW_DOWN, i18n::display("side_panel.settings.custom_tabs.move_down"), (at + 1).min(last)),
        (&icons::CHEVRON_DOWN, say("view.favorite.order.move_to_bottom"), last),
    ];
    menu = menu.separator();
    for (icon, label, to) in places {
        let id = it.id.clone();
        menu = item(menu, icon, label, false, move |s, _| super::order::place(s, kind, &id, to));
    }
    menu.separator()
}
