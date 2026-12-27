//! What can be done with a favorite friend.

use rune_kit::Menu;
use vrcx_0_application::game::{InstanceLaunchInput, InstanceLaunchMode, InstanceLaunchOutcome};

use super::items::Item;
use super::menus::{item, joinable, say, web};
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::icons;
use crate::ui::Confirm;
use crate::vrchatweburls;

pub fn entries(mut menu: Menu, s: &State, it: &Item) -> Menu {
    let (id, name) = (it.id.clone(), it.title.clone());
    menu = web(menu, vrchatweburls::user_url(&id));
    if id == s.store.me() {
        return menu;
    }
    let (asked, to) = (id.clone(), name.clone());
    menu = item(menu, &icons::MAIL, say("dialog.user.actions.request_invite"), false, move |s, tx| {
        crate::features::invites::request_invite(s, &asked, &to, false, tx);
    });
    let here = crate::features::invites::current_location(s);
    if crate::features::invites::may_invite(s, &here) {
        let (to, name) = (id.clone(), name.clone());
        menu = item(menu, &icons::SEND, say("dialog.user.actions.invite"), false, move |s, _| {
            ask_invite(s, &to, &name);
        });
    }
    let boops = s.store.session.as_ref().is_some_and(|session| {
        session.user["isBoopingEnabled"].as_bool() == Some(true)
    });
    if boops {
        menu = item(menu, &icons::HAND, say("dialog.user.actions.send_boop"), false, move |s, tx| {
            crate::features::invites::boop(s, &id, &name, tx);
        });
    }
    if joinable(&it.location) {
        menu = location_entries(menu, &it.location);
    }
    menu
}

fn location_entries(mut menu: Menu, location: &str) -> Menu {
    let world_id = parse_location(location).world_id;
    menu = item(menu.separator(), &icons::GLOBE, i18n::t("ui.dock.view_world", "View world"), false, move |s, tx| {
        let kind = crate::entitydialog::Kind::World;
        crate::shell::inspect(s, kind, &world_id, "", tx);
    });
    let tag = location.to_owned();
    menu = item(menu, &icons::GAMEPAD2, say("dialog.launch.open_ingame"), false, move |s, _| {
        open_in_game(s, &tag);
    });
    let tag = location.to_owned();
    item(menu, &icons::LOG_IN, say("dialog.launch.self_invite"), false, move |s, tx| {
        let me = s.store.me().to_owned();
        crate::features::invites::invite_to_instance(s, &tag, vec![me], tx);
    })
}

fn ask_invite(s: &mut State, user_id: &str, name: &str) {
    let user_id = user_id.to_owned();
    s.ui.confirm = Some(Confirm::new(
        say("view.favorites.modal.send_invite"),
        name.to_owned(),
        say("view.favorites.modal.invite"),
        move |s: &mut State, tx| {
            let here = crate::features::invites::current_location(s);
            crate::features::invites::invite_to_instance(s, &here, vec![user_id.clone()], tx);
        },
    ));
}

fn open_in_game(s: &mut State, location: &str) {
    let parsed = parse_location(location);
    if !parsed.is_real_instance || parsed.instance_id.is_empty() {
        return;
    }
    let input = InstanceLaunchInput {
        location: format!("{}:{}", parsed.world_id, parsed.instance_id),
        short_name: parsed.short_name,
        mode: InstanceLaunchMode::OpenOnly,
    };
    s.backend.call(
        "app__vrchat_instance_join",
        move |host| async move { host.instance_launch().join(input).await },
        |s, result: Result<InstanceLaunchOutcome, String>, _| {
            let failed = "view.favorite.error.unable_to_open_this_instance_in_vrchat";
            match result {
                Ok(InstanceLaunchOutcome::Opened) => {
                    let said = "view.favorite.success.vrchat_launch_request_sent";
                    s.ui.toasts.success(i18n::display(said));
                }
                Ok(InstanceLaunchOutcome::SelfInvited) => {
                    s.ui.toasts.success(i18n::display("message.invite.self_sent"));
                }
                Ok(InstanceLaunchOutcome::Failed { reason }) if !reason.is_empty() => {
                    s.ui.toasts.error(reason);
                }
                Ok(InstanceLaunchOutcome::Failed { .. }) => {
                    s.ui.toasts.error(i18n::display(failed));
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}
