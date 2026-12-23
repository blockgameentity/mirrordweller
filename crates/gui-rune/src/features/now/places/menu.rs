//! What a right click on a friend or a place offers.

use rune::{El, Tx, el};
use rune_kit::{Kit, Menu, MenuItem, context_menu};

use super::{Target, mine};
use crate::entitydialog::Kind;
use crate::features::invites;
use crate::features::now::info::world_name;
use crate::features::now::{join, labels};
use crate::features::now::parts::inspect;
use crate::i18n;
use crate::location::{is_real_instance, parse_location};
use crate::state::State;

fn close(s: &mut State) {
    s.features.now.places.menu = None;
}

fn item(label: String, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        close(s);
        act(s, tx);
    })
}

/// The menu's anchor, to place in the page, while one is open.
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) -> Option<El> {
    let (target, at) = s.features.now.places.menu.clone()?;
    let trigger = el().key("now-menu-anchor").size(0.0, 0.0);
    let menu = context_menu("now-menu", trigger, Some(at)).on_close(close);
    let menu = match &target {
        Target::Friend(id) => friend(s, k, menu, id),
        Target::Instance(location) => place(s, k, menu, location),
    };
    Some(menu.build(k, layer))
}

fn world_item(s: &State, menu: Menu, location: &str) -> Menu {
    let (title, world) = (world_name(s, location, None), location.to_owned());
    menu.item(item(i18n::display("view.friend_list.label.world"), move |s, tx| {
        inspect(s, Kind::World, &world, &title, tx);
    }))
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
        }));
    }
    if can_join {
        for entry in invites::launch_menu_closing(s, k, location, close) {
            menu = menu.item(entry);
        }
        menu = menu
            .item(item(i18n::t("ui.now.launch", "Launch\u{2026}"), move |s, tx| {
                join::launch(s, &launch, tx);
            }))
            .item(item(i18n::display("dialog.launch.self_invite"), move |s, _| {
                join::self_invite(s, &me);
            }));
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
        }));
    }
    travel(s, k, menu, location)
}

fn friend(s: &State, k: &Kit, menu: Menu, user_id: &str) -> Menu {
    let Some(friend) = s.store.roster.friends.get(user_id) else { return menu };
    let (id, name) = (friend.id.clone(), friend.name.clone());
    let location = if s.features.now.live.observed.iter().any(|seen| seen.user_id == id) {
        mine(s)
    } else {
        friend.instance().unwrap_or_default().to_owned()
    };
    let (open_id, open_name) = (id.clone(), name.clone());
    let mut menu = menu.item(item(i18n::display("table.playerList.user"), move |s, tx| {
        inspect(s, Kind::User, &open_id, &open_name, tx);
    }));
    if is_real_instance(&location) {
        menu = world_item(s, menu, &location);
    }
    menu = travel(s, k, menu, &location).separator();
    if !join::invite_location(s).is_empty() {
        let (id, name) = (id.clone(), name.clone());
        menu = menu.item(item(i18n::display("dialog.user.actions.invite"), move |s, _| {
            join::invite(s, &id, &name);
        }));
    }
    let (ask_id, ask_name) = (id.clone(), name.clone());
    menu = menu.item(item(labels::request_invite("dialog.user.actions.request_invite"), move |s, _| {
        join::request_invite(s, &ask_id, &ask_name);
    }));
    if join::can_boop(s) {
        menu = menu.item(item(i18n::display("dialog.user.actions.send_boop"), move |s, tx| {
            invites::boop(s, &id, &name, tx);
        }));
    }
    menu
}
