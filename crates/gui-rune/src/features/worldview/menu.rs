//! The panel's buttons: the one main action, favourite, and everything else.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Kit, Menu, MenuItem};
use vrcx_0_contracts::vrchat_requests::WorldRatingValue;

use super::create_model::Preset;
use super::model::World;
use super::{Tab, actions, assets, create, edit, image};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::{icons, more_button};

const MENU: &str = "world-more";

/// A menu row that closes the menu and then acts.
fn item(label: String, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        s.ui.open = None;
        act(s, tx);
    })
}

pub fn bar(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World) -> El {
    let location = s.features.worldview.location.clone();
    let joinable = crate::features::invites::concrete(&location).is_some();
    let mut buttons = Vec::new();
    if joinable {
        buttons.push(
            Button::new(i18n::t("ui.worldview.join", "Join"))
                .variant(ButtonVariant::Contrast)
                .on_press_tx(move |s: &mut State, tx| crate::features::invites::launch(s, &location, tx))
                .build(k)
                .key("world-join"),
        );
    }
    let variant = if joinable { ButtonVariant::Neutral } else { ButtonVariant::Contrast };
    let (id, name) = (world.id.clone(), world.name.clone());
    let kept = s.store.favorites.has_world(&world.id);
    buttons.push(
        Button::new(i18n::display("dialog.world.actions.new_instance"))
            .variant(variant)
            .on_press_tx(|s: &mut State, _| create::open(s, false, Preset::default()))
            .build(k)
            .key("world-new-instance"),
    );
    let favorite = crate::ui::favorite_button(k, "world-favorite", kept, move |s, tx| {
        crate::features::favorites::edit(s, crate::favorites::Kind::World, &id, &name, tx);
    });
    crate::ui::action_bar("world-actions", buttons, vec![favorite, more(s, k, layer, world)])
}

fn more(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World) -> El {
    let trigger = more_button(k, "world-more-button", MENU);
    let menu = Menu::new(MENU.to_owned())
        .trigger(trigger)
        .open(s.ui.is_open(MENU))
        .on_close(|s: &mut State| s.ui.open = None);
    let menu = general(s, menu, world);
    let menu = if actions::can_manage(s) { manage(menu, world) } else { menu };
    local(s, menu).build(k, layer)
}

fn general(s: &State, menu: Menu, world: &World) -> Menu {
    let open_label = if s.store.connection.game_running {
        "dialog.world.actions.new_instance_and_open_ingame"
    } else {
        "dialog.world.actions.new_instance_and_self_invite"
    };
    let home = if actions::is_home(s) {
        "dialog.world.actions.reset_home"
    } else {
        "dialog.world.actions.make_home"
    };
    let rating = s.features.worldview.personal.rating;
    let (id, name) = (world.id.clone(), world.name.clone());
    let (history_id, history_name) = (id.clone(), name.clone());
    let url = crate::vrchatweburls::world_url(&world.id);
    let (copy_url, copy_id) = (url.clone(), world.id.clone());
    menu.item(item(i18n::display("common.actions.refresh"), |s, _| {
        super::load::refresh(s);
        s.ui.toasts.success(i18n::display("dialog.world.success.world_refreshed"));
    }).icon(&icons::REFRESH_CW))
    .item(item(i18n::display(open_label), |s, _| create::open(s, true, Preset::default())).icon(&icons::LOG_IN))
    .item(item(i18n::display(home), |s, _| actions::toggle_home(s)).icon(&icons::HOUSE))
    .item(item(i18n::display("dialog.world.actions.show_previous_instances"), move |s, tx| {
        crate::features::invites::previous_instances(s, Kind::World, &history_id, &history_name, tx);
    }).icon(&icons::HISTORY))
    .item(
        item(i18n::display("dialog.world.actions.like"), |s, _| actions::rate(s, WorldRatingValue::Like)).icon(&icons::THUMBS_UP)
            .checked(rating == 1),
    )
    .item(
        item(i18n::display("dialog.world.actions.dislike"), |s, _| {
            actions::rate(s, WorldRatingValue::Dislike);
        }).icon(&icons::THUMBS_DOWN)
        .checked(rating == -1),
    )
    .separator()
    .item(item(i18n::display("dialog.world.actions.share"), actions::share).icon(&icons::SHARE2))
    .item(item(i18n::display("message.external_link.copy_link"), move |s, tx| {
        actions::copy(s, tx, &copy_url, "ui.favorites.link_copied");
    }).icon(&icons::LINK))
    .item(item(i18n::display("common.actions.view_on_website"), move |s, tx| {
        actions::open_url(s, tx, &url);
    }).icon(&icons::EXTERNAL_LINK))
    .item(item(i18n::display("dialog.world.info.copy_id"), move |s, tx| {
        actions::copy(s, tx, &copy_id, "message.world.id_copied");
    }).icon(&icons::COPY))
}

fn manage(menu: Menu, world: &World) -> Menu {
    let published = world.is_published();
    let package = crate::fileutils::replace_vrchat_package_url(Some(&world.package_url()));
    let mut menu = menu
        .separator()
        .group_label(i18n::display("dialog.world.actions.manage_world"))
        .item(item(i18n::display("dialog.world.actions.edit_details"), |s, _| {
            edit::open(s, edit::Kind::Details);
        }).icon(&icons::PENCIL))
        .item(item(i18n::display("dialog.world.actions.change_image"), image::pick).icon(&icons::IMAGE))
        .item(item(i18n::display("dialog.world.actions.change_warnings_settings_tags"), |s, _| {
            edit::open(s, edit::Kind::Tags);
        }).icon(&icons::TAGS))
        .item(item(i18n::display("dialog.world.actions.change_allowed_video_player_domains"), |s, _| {
            edit::open(s, edit::Kind::Domains);
        }).icon(&icons::GLOBE));
    if !package.is_empty() {
        menu = menu.item(item(i18n::display("dialog.world.actions.download_package"), move |s, tx| {
            actions::open_url(s, tx, &package);
        }).icon(&icons::DOWNLOAD));
    }
    let publish = if published {
        item(i18n::display("dialog.world.actions.unpublish"), |s, _| actions::ask_publish(s, false)).icon(&icons::EYE_OFF)
            .danger(true)
    } else {
        item(i18n::display("dialog.world.actions.publish_to_labs"), |s, _| actions::ask_publish(s, true)).icon(&icons::UPLOAD)
    };
    menu.item(publish).item(
        item(i18n::display("dialog.world.actions.delete"), |s, _| actions::ask_delete(s)).icon(&icons::TRASH2).danger(true),
    )
}

fn local(s: &State, menu: Menu) -> Menu {
    let personal = &s.features.worldview.personal;
    if personal.cache.is_none() && !personal.persist {
        return menu;
    }
    let mut menu = menu.separator().group_label(i18n::display("dialog.world.actions.local_records"));
    if let Some((bytes, _)) = personal.cache {
        let size = crate::bytes::format_bytes(bytes as f64);
        let open = format!("{} ({size})", i18n::display("dialog.world.actions.open_cache"));
        menu = menu
            .item(item(open, |s, _| assets::open_folder(s)).icon(&icons::FOLDER_OPEN))
            .item(item(i18n::display("dialog.world.actions.delete_cache_tooltip"), |s, _| {
                assets::delete_cache(s);
            }).icon(&icons::TRASH2));
    }
    if personal.persist {
        menu = menu.item(
            item(i18n::display("dialog.world.actions.delete_persistent_data"), |s, _| {
                actions::ask_delete_persistent_data(s);
            }).icon(&icons::TRASH2)
            .danger(true),
        );
    }
    menu
}

/// The tabs this world has.
#[must_use]
pub fn tabs(s: &State) -> Vec<(Tab, String)> {
    let store = s.features.worldview.world.as_ref().is_some_and(|world| !world.store_id.is_empty());
    let mut tabs = vec![
        (Tab::Instances, i18n::display("dialog.world.instances.header")),
        (Tab::Info, i18n::display("dialog.world.info.header")),
        (Tab::Visits, i18n::display("dialog.previous_instances.header")),
    ];
    if s.features.worldview.shots.supported {
        tabs.push((Tab::Screenshots, i18n::t("ui.worldview.screenshots", "Screenshots")));
    }
    if store {
        tabs.push((Tab::Store, i18n::display("economy.store_header")));
    }
    tabs.push((Tab::Json, "JSON".to_owned()));
    tabs
}
