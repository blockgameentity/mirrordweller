//! What a right click on a friend or a place offers.

use rune::{El, Tx, el};
use rune_kit::{Kit, Menu, MenuItem, context_menu};

use super::{Target, mine};
use crate::entitydialog::Kind;
use crate::features::invites;
use crate::features::now::info::world_name;
use crate::features::now::{join, labels};
use crate::features::now::parts::inspect;
use crate::features::now::players;
use crate::i18n;
use crate::location::{is_real_instance, parse_location};
use crate::state::State;
use crate::ui::icons;

fn close(s: &mut State) {
    s.features.now.places.menu = None;
}

fn item(label: String, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        close(s);
        act(s, tx);
    })
}

/// The menu's anchor, to place in the page, while one is open. A dashboard shows both
/// pages at once, so each builds only its own: `of_player` is my instance's.
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>, of_player: bool) -> Option<El> {
    let (target, at) = s.features.now.places.menu.clone()?;
    if matches!(target, Target::Player { .. }) != of_player {
        return None;
    }
    let trigger = el().key("now-menu-anchor").size(0.0, 0.0);
    let menu = context_menu("now-menu", trigger, Some(at)).on_close(close);
    let menu = match &target {
        Target::Friend(id) => friend(s, k, menu, id),
        Target::Instance(location) => place(s, k, menu, location),
        Target::Player { id, .. } if s.store.roster.friends.contains_key(id) => friend(s, k, menu, id),
        Target::Player { id, name } => player(menu, id, name),
    };
    Some(menu.build(k, layer))
}

fn world_item(s: &State, menu: Menu, location: &str) -> Menu {
    let (title, world) = (world_name(s, location, None), location.to_owned());
    menu.item(item(i18n::t("ui.dock.view_world", "View world"), move |s, tx| {
        inspect(s, Kind::World, &world, &title, tx);
    }).icon(&icons::GLOBE))
}

/// Open in game, launch and self-invite, for an instance I can get into.
fn travel(s: &State, k: &Kit, mut menu: Menu, location: &str) -> Menu {
    if !is_real_instance(location) {
        return menu;
    }
    let (open, launch, me) = (location.to_owned(), location.to_owned(), location.to_owned());
    menu = menu.separator();
    let can_join = join::can_join_here(s, location);
    // The launch entries bring "Open in game" with them.
    if !can_join && s.features.now.live.game_running {
        menu = menu.item(item(i18n::display("dialog.instance.action.open_in_game"), move |s, _| {
            join::open_in_game(s, &open);
        }).icon(&icons::GAMEPAD2));
    }
    if can_join {
        for entry in invites::launch_menu_closing(s, k, location, close) {
            menu = menu.item(entry);
        }
        menu = menu
            .item(item(i18n::display("component.instance_action_bar.join"), move |s, tx| {
                join::launch(s, &launch, tx);
            }).icon(&icons::ROCKET))
            .item(item(i18n::display("dialog.launch.self_invite"), move |s, _| {
                join::self_invite(s, &me);
            }).icon(&icons::LOG_IN));
    }
    menu
}

fn place(s: &State, k: &Kit, mut menu: Menu, location: &str) -> Menu {
    menu = world_item(s, menu, location);
    let parsed = parse_location(location);
    if let Some(group) = parsed.group_id.filter(|id| !id.is_empty()) {
        let title = crate::features::now::labels::group(s, location).unwrap_or_default();
        menu = menu.item(item(i18n::display("view.friend_list.label.group"), move |s, tx| {
            inspect(s, Kind::Group, &group, &title, tx);
        }).icon(&icons::USERS_ROUND));
    }
    travel(s, k, menu, location)
}

/// What there is to do with a stranger. Asking to be friends is on their profile.
fn player(mut menu: Menu, id: &str, name: &str) -> Menu {
    let open = (id.to_owned(), name.to_owned());
    menu = menu.item(item(i18n::display("common.actions.view_profile"), move |s, tx| {
        players::open(s, &open.0, &open.1, tx);
    }).icon(&icons::USER));
    if !id.is_empty() {
        let met = (id.to_owned(), name.to_owned());
        menu = menu.item(item(i18n::display("dialog.user.actions.show_previous_instances"), move |s, tx| {
            invites::previous_instances(s, Kind::User, &met.0, &met.1, tx);
        }).icon(&icons::HISTORY));
    }
    menu = menu.separator();
    let copied = |label: String, value: &str| {
        let value = value.to_owned();
        item(label, move |s, tx| {
            tx.copy(value.clone());
            s.ui.toasts.success(i18n::display("common.actions.copied"));
        })
        .icon(&icons::COPY)
    };
    menu = menu.item(copied(i18n::display("dialog.user.info.copy_display_name"), name));
    if !id.is_empty() {
        menu = menu.item(copied(i18n::display("dialog.user.info.copy_id"), id));
    }
    menu
}

fn friend(s: &State, k: &Kit, menu: Menu, user_id: &str) -> Menu {
    let Some(friend) = s.store.roster.friends.get(user_id) else { return menu };
    let (id, name) = (friend.id.clone(), friend.name.clone());
    let location = if crate::features::now::with_me(s, &id) {
        mine(s)
    } else {
        friend.instance().unwrap_or_default().to_owned()
    };
    let (open_id, open_name) = (id.clone(), name.clone());
    let mut menu = menu.item(item(i18n::display("table.playerList.user"), move |s, tx| {
        inspect(s, Kind::User, &open_id, &open_name, tx);
    }).icon(&icons::USER));
    if is_real_instance(&location) {
        menu = world_item(s, menu, &location);
    }
    menu = travel(s, k, menu, &location).separator();
    if !join::invite_location(s).is_empty() {
        let (id, name) = (id.clone(), name.clone());
        menu = menu.item(item(i18n::display("dialog.user.actions.invite"), move |s, _| {
            join::invite(s, &id, &name);
        }).icon(&icons::SEND));
    }
    let (ask_id, ask_name) = (id.clone(), name.clone());
    menu = menu.item(item(labels::request_invite("dialog.user.actions.request_invite"), move |s, _| {
        join::request_invite(s, &ask_id, &ask_name);
    }).icon(&icons::MAIL));
    if join::can_boop(s) {
        menu = menu.item(item(i18n::display("dialog.user.actions.send_boop"), move |s, tx| {
            invites::boop(s, &id, &name, tx);
        }).icon(&icons::HAND));
    }
    menu
}
