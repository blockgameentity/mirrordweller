//! What can be done with a room besides joining it.

use rune::El;
use rune_kit::{Kit, Menu, MenuItem};
use vrcx_0_application::game::InstanceLaunchMode;

use super::instances::allowed;
use super::instances_model::{Detail, Row};
use super::{actions, edit, instance_actions};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::icons;

fn supporter(s: &State) -> bool {
    s.store.session.as_ref().is_some_and(|session| {
        session.user["$isVRCPlus"].as_bool() == Some(true)
            || session.user["tags"]
                .as_array()
                .is_some_and(|tags| tags.iter().any(|tag| tag.as_str() == Some("system_supporter")))
    })
}

/// What the menu of the room at `location` is open under.
pub fn key(location: &str) -> String {
    format!("room-menu-{location}")
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>, room: &Row, detail: Option<&Detail>) -> El {
    let location = room.location.clone();
    let id = key(&location);
    let trigger = crate::ui::more_button(k, format!("{id}-button"), &id);
    let item = |label: String, act: fn(&mut State, String, &mut rune::Tx)| {
        let target = location.clone();
        MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
            s.ui.open = None;
            act(s, target.clone(), tx);
        })
    };
    let owner = detail.map(|it| it.text("ownerId").to_owned()).filter(|id| !id.is_empty());
    let mine = owner.or_else(|| parse_location(&location).user_id).is_some_and(|id| id == s.store.me());
    let folded = s.features.worldview.rooms.open.contains(&location);
    let details = if folded {
        i18n::t("ui.worldview.hide_details", "Hide details")
    } else {
        i18n::display("common.actions.view_details")
    };
    let mut menu = Menu::new(id.clone())
        .trigger(trigger)
        .open(s.ui.is_open(&id))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(item(i18n::display("dialog.instance.label.self_invite"), |s, location, _| {
            instance_actions::launch(s, &location, InstanceLaunchMode::SelfInviteOnly);
        }).icon(&icons::LOG_IN));
    // The ways into it first, then what there is to know about it.
    for entry in crate::features::invites::launch_menu(s, k, &location) {
        menu = menu.item(entry);
    }
    let mut menu = menu
        .separator()
        .item(item(details, |s, location, _| {
            let open = &mut s.features.worldview.rooms.open;
            if !open.remove(&location) {
                open.insert(location);
            }
        }).icon(&icons::INFO))
        .item(item(i18n::display("dialog.user.info.refresh_instance_info"), |s, location, _| {
            instance_actions::refresh(s, location);
        }).icon(&icons::REFRESH_CW))
        .item(item(i18n::display("message.external_link.copy_link"), |s, location, tx| {
            let parsed = parse_location(&location);
            let url = crate::vrchatweburls::launch_url(crate::vrchatweburls::LaunchUrl {
                world_id: &parsed.world_id,
                instance_id: &parsed.instance_id,
                short_name: &parsed.short_name,
            });
            actions::copy(s, tx, &url, "ui.favorites.link_copied");
        }).icon(&icons::LINK))
        .item(item(i18n::display("dialog.world.actions.show_previous_instances"), |s, _, tx| {
            let wv = &s.features.worldview;
            let (id, name) = (wv.id.clone(), wv.world.as_ref().map(|w| w.name.clone()).unwrap_or_default());
            crate::features::invites::previous_instances(s, Kind::World, &id, &name, tx);
        }).icon(&icons::HISTORY));
    if (mine && supporter(s)) || allowed(s, &location, "group-instance-manage") {
        menu = menu.item(item(i18n::display("component.instance_action_bar.rename.header"), |s, location, _| {
            edit::rename(s, location);
        }).icon(&icons::PENCIL));
    }
    if allowed(s, &location, "group-instance-manage") && allowed(s, &location, "group-instance-calendar-link") {
        menu = menu.item(item(
            i18n::display("component.instance_action_bar.calendar_link.header"),
            |s, location, _| super::edit_event::calendar(s, location),
        ).icon(&icons::CALENDAR));
    }
    if (mine || allowed(s, &location, "group-instance-moderate")) && !detail.is_some_and(Detail::closed) {
        menu = menu.separator().item(
            item(i18n::display("dialog.instance.action.close_instance"), |s, location, _| {
                instance_actions::ask_close(s, location);
            }).icon(&icons::X)
            .danger(true),
        );
    }
    menu.build(k, layer)
}
