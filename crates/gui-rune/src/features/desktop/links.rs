//! `vrcx-0://` links and clicked notifications.

use std::cell::RefCell;

use rune::Tx;
use vrcx_0_runtime_host_desktop::deep_link::{DeepLinkAction, parse_deep_link};
use vrcx_0_runtime_host_desktop::notification::{
    DesktopNotificationAction, DesktopNotificationTarget,
};

use crate::features::{favorites, invites};
use super::mode;
use crate::entitydialog::Kind;
use crate::shell;
use crate::state::State;

thread_local! {
    /// Links that arrived before there was a session to open them in.
    static PENDING: RefCell<Vec<DeepLinkAction>> = const { RefCell::new(Vec::new()) };
}

/// A link from the command line or a second launch.
pub fn arrived(s: &mut State, link: &str, tx: &mut Tx) {
    let Some(action) = parse_deep_link(link) else {
        return;
    };
    PENDING.with_borrow_mut(|pending| pending.push(action));
    mode::show(s, tx);
    if !drain(s, tx) {
        super::app::poke();
    }
}

/// Opens what is waiting once somebody is signed in. A locked app drops it.
pub fn drain(s: &mut State, tx: &mut Tx) -> bool {
    if PENDING.with_borrow(Vec::is_empty) {
        return false;
    }
    let locked = s.backend.host().is_some_and(|host| host.privacy_lock().is_locked());
    if locked {
        PENDING.with_borrow_mut(Vec::clear);
        return false;
    }
    if !s.signed_in {
        return false;
    }
    for action in PENDING.take() {
        open(s, action, tx);
    }
    true
}

fn open(s: &mut State, action: DeepLinkAction, tx: &mut Tx) {
    match action {
        DeepLinkAction::OpenWorld { world_id } => inspect(s, Kind::World, &world_id, tx),
        DeepLinkAction::OpenAvatar { avatar_id } => inspect(s, Kind::Avatar, &avatar_id, tx),
        DeepLinkAction::OpenInstance {
            world_id,
            instance_id,
            short_name,
            launch_token,
        } => {
            inspect(s, Kind::World, &world_id, tx);
            let location = format!("{world_id}:{instance_id}");
            invites::launch_linked(s, &location, short_name, launch_token, tx);
        }
        DeepLinkAction::ImportCollection { collection_id } => {
            favorites::import_shared_collection(s, &collection_id, tx);
        }
    }
}

/// What clicking a notification (or the desktop widget) asks for, if it still belongs to
/// the signed-in account.
pub fn activate(s: &mut State, action: &DesktopNotificationAction, tx: &mut Tx) {
    let owner = s
        .backend
        .host()
        .map(|host| host.auth_scope_snapshot().current_user_id);
    if owner.is_some_and(|owner| owner != action.owner_user_id.as_str()) {
        return;
    }
    match &action.target {
        DesktopNotificationTarget::OpenUserProfile { user_id } => {
            inspect(s, Kind::User, user_id, tx);
        }
        DesktopNotificationTarget::OpenGroupProfile { group_id } => {
            inspect(s, Kind::Group, group_id, tx);
        }
        DesktopNotificationTarget::OpenLocation { location } => {
            let world = location.split_once(':').map_or(location.as_str(), |(id, _)| id);
            inspect(s, Kind::World, world, tx);
        }
    }
}

fn inspect(s: &mut State, kind: Kind, id: &str, tx: &mut Tx) {
    shell::inspect(s, kind, id, "", tx);
}
