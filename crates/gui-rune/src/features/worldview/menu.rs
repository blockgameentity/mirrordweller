//! The panel's buttons: the one main action, favourite, and everything else.

use rune::{El, Tx, row};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Menu, MenuItem};
use vrcx_0_contracts::vrchat_requests::WorldRatingValue;

use super::create_model::Preset;
use super::model::World;
use super::{Tab, actions, assets, create, edit, image};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;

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
    let mut bar = row().key("world-actions").w_full().flex_wrap().gap(6.0).items_center();
    if joinable {
        bar = bar.child(
            Button::new(i18n::t("ui.worldview.join", "Join"))
                .variant(ButtonVariant::Contrast)
                .control_size(ControlSize::Small)
                .on_press_tx(move |s: &mut State, tx| crate::features::invites::launch(s, &location, tx))
                .build(k)
                .key("world-join"),
        );
    }
    let variant = if joinable { ButtonVariant::Neutral } else { ButtonVariant::Contrast };
    bar = bar.child(
        Button::new(i18n::display("dialog.world.actions.new_instance"))
            .variant(variant)
            .control_size(ControlSize::Small)
            .on_press_tx(|s: &mut State, _| create::open(s, false, Preset::default()))
            .build(k)
            .key("world-new-instance"),
    );
    let (id, name) = (world.id.clone(), world.name.clone());
    bar = bar.child(
        Button::new(i18n::display("dialog.screenshot_metadata.favorite"))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press_tx(move |s: &mut State, tx| {
                crate::features::favorites::edit(s, crate::favorites::Kind::World, &id, &name, tx);
            })
            .build(k)
            .key("world-favorite"),
    );
    bar.child(more(s, k, layer, world))
}

fn more(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World) -> El {
    let trigger = Button::new(i18n::display("accessibility.more"))
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(|s: &mut State| s.ui.toggle(MENU))
        .build(k)
        .key("world-more-button");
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
    }))
    .item(item(i18n::display(open_label), |s, _| create::open(s, true, Preset::default())))
    .item(item(i18n::display(home), |s, _| actions::toggle_home(s)))
    .item(item(i18n::display("dialog.world.actions.show_previous_instances"), move |s, tx| {
        crate::features::invites::previous_instances(s, Kind::World, &history_id, &history_name, tx);
    }))
    .item(
        item(i18n::display("dialog.world.actions.like"), |s, _| actions::rate(s, WorldRatingValue::Like))
            .checked(rating == 1),
    )
    .item(
        item(i18n::display("dialog.world.actions.dislike"), |s, _| {
            actions::rate(s, WorldRatingValue::Dislike);
        })
        .checked(rating == -1),
    )
    .item(item(i18n::t("ui.worldview.ask_assistant", "Ask the assistant"), move |s, tx| {
        crate::features::assistant::ask_about(s, Kind::World, &id, &name, tx);
    }))
    .separator()
    .item(item(i18n::display("dialog.world.actions.share"), actions::share))
    .item(item(i18n::display("dialog.world.info.copy_url"), move |s, tx| {
        actions::copy(s, tx, &copy_url, "message.world.url_copied");
    }))
    .item(item(i18n::display("common.actions.view_on_website"), move |s, tx| {
        actions::open_url(s, tx, &url);
    }))
    .item(item(i18n::display("dialog.world.info.copy_id"), move |s, tx| {
        actions::copy(s, tx, &copy_id, "message.world.id_copied");
    }))
}

fn manage(menu: Menu, world: &World) -> Menu {
    let published = world.is_published();
    let package = crate::fileutils::replace_vrchat_package_url(Some(&world.package_url()));
    let mut menu = menu
        .separator()
        .group_label(i18n::display("dialog.world.actions.manage_world"))
        .item(item(i18n::display("dialog.world.actions.edit_details"), |s, _| {
            edit::open(s, edit::Kind::Details);
        }))
        .item(item(i18n::display("dialog.world.actions.change_image"), image::pick))
        .item(item(i18n::display("dialog.world.actions.change_warnings_settings_tags"), |s, _| {
            edit::open(s, edit::Kind::Tags);
        }))
        .item(item(i18n::display("dialog.world.actions.change_allowed_video_player_domains"), |s, _| {
            edit::open(s, edit::Kind::Domains);
        }));
    if !package.is_empty() {
        menu = menu.item(item(i18n::display("dialog.world.actions.download_package"), move |s, tx| {
            actions::open_url(s, tx, &package);
        }));
    }
    let publish = if published {
        item(i18n::display("dialog.world.actions.unpublish"), |s, _| actions::ask_publish(s, false))
            .danger(true)
    } else {
        item(i18n::display("dialog.world.actions.publish_to_labs"), |s, _| actions::ask_publish(s, true))
    };
    menu.item(publish).item(
        item(i18n::display("dialog.world.actions.delete"), |s, _| actions::ask_delete(s)).danger(true),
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
            .item(item(open, |s, _| assets::open_folder(s)))
            .item(item(i18n::display("dialog.world.actions.delete_cache_tooltip"), |s, _| {
                assets::delete_cache(s);
            }));
    }
    if personal.persist {
        menu = menu.item(
            item(i18n::display("dialog.world.actions.delete_persistent_data"), |s, _| {
                actions::ask_delete_persistent_data(s);
            })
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
