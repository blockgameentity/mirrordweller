//! The right-click menus of the dock.

use rune::{El, Tx};
use rune_kit::{Kit, Menu, MenuItem};
use serde_json::json;

use super::self_menu::{close, fill};
use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::location::parse_location;
use crate::shell::slice::{self, Context, Target};
use crate::state::State;
use crate::store::Presence;
use crate::ui::icons;

/// Where the user would invite someone from, when VRChat allows it.
/// The instance you are in, when others can be invited to it.
pub(crate) fn invite_location(s: &State) -> Option<String> {
    let me = s.store.me();
    let location = slice::read(s, |sh| {
        let game = super::facts::game_location(s, sh);
        if !game.is_empty() {
            return game;
        }
        super::facts::myself(s, sh)
            .and_then(|me| me.instance().map(str::to_owned))
            .unwrap_or_default()
    });
    let parsed = parse_location(&location);
    if !crate::location::is_usable_instance(&parsed) {
        return None;
    }
    let open = matches!(parsed.access_type.as_str(), "public" | "group")
        || parsed.user_id.as_deref() == Some(me);
    let closed = !open && matches!(parsed.access_type.as_str(), "invite" | "friends");
    (!closed && (open || !location.is_empty())).then_some(location)
}

/// Whether the user may invite themself there.
#[must_use]
pub fn can_self_invite(s: &State, location: &str) -> bool {
    let parsed = parse_location(location);
    if !crate::location::is_usable_instance(&parsed)
        || slice::read(s, |sh| sh.population.get(location).is_some_and(|p| p.closed))
    {
        return false;
    }
    if parsed.user_id.as_deref() == Some(s.store.me()) {
        return true;
    }
    match parsed.access_type.as_str() {
        "invite" | "invite+" => false,
        "friends" => parsed.user_id.as_ref().is_some_and(|id| s.store.roster.friends.contains_key(id)),
        _ => true,
    }
}

pub fn self_invite(s: &mut State, location: &str) {
    let parsed = parse_location(location);
    s.backend.call(
        "app__vrchat_instance_self_invite",
        move |host| async move {
            let response = host
                .vrchat_remote()
                .instance_self_invite(parsed.world_id, parsed.instance_id, {
                    serde_json::from_value(json!(parsed.short_name)).map_err(|e| e.to_string())?
                })
                .await
                .map_err(|e| e.to_string())?;
            if response.status >= 400 {
                return Err(format!("VRChat answered {}", response.status));
            }
            Ok::<_, String>(())
        },
        |s, result, _tx| match result {
            Ok(()) => s.ui.toasts.success(i18n::display("message.invite.self_sent")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Whether an action was aimed at this person within the cooldown.
fn recent(s: &State, user_id: &str, action: &str) -> bool {
    slice::read(s, |sh| {
        use crate::shell::config;
        if !config::flag(sh, "recentActionCooldownEnabled", false) {
            return false;
        }
        let minutes: i64 = config::get(sh, "recentActionCooldownMinutes")
            .and_then(|raw| raw.parse().ok())
            .unwrap_or(60);
        config::get(sh, "VRCX_recentActions")
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
            .and_then(|all| all.get(format!("{}:{user_id}:{action}", s.store.me()))?.as_i64())
            .is_some_and(|at| crate::shell::sync::now_ms() - at < minutes.clamp(1, 1440) * 60_000)
    })
}

fn item(
    label: &str,
    glyph: &'static rune::Icon,
    enabled: bool,
    act: impl Fn(&mut State, &mut Tx) + 'static,
) -> MenuItem {
    titled(i18n::display(label), glyph, enabled, act)
}

fn titled(
    label: String,
    glyph: &'static rune::Icon,
    enabled: bool,
    act: impl Fn(&mut State, &mut Tx) + 'static,
) -> MenuItem {
    MenuItem::new(label).icon(glyph).disabled(!enabled).on_select_tx(
        move |s: &mut State, tx| {
            close(s);
            act(s, tx);
        },
    )
}

/// "Open in game", VR and Desktop, for a place the user can get into.
fn launch_entries(s: &State, k: &Kit, mut menu: Menu, location: &str) -> Menu {
    for entry in crate::features::invites::launch_menu_closing(s, k, location, close) {
        menu = menu.item(entry);
    }
    menu
}

/// What can be done with a friend, wherever they are listed.
pub fn friend(s: &State, k: &Kit, mut menu: Menu, id: &str) -> Menu {
    let Some(found) = s.store.roster.friends.get(id) else { return menu };
    let location = found.instance().unwrap_or_default().to_owned();
    let online = matches!(found.presence, Presence::InGame(_));
    let usable = can_self_invite(s, &location);
    let invite = invite_location(s);
    let (user, name) = (found.id.clone(), found.name.clone());
    let args = || (user.clone(), name.clone());
    let (u, n) = args();
    menu = menu
        .item(item("common.actions.view_profile", &icons::USER, true, move |s, tx| {
            crate::shell::inspect(s, Entity::User, &u, &n, tx);
        }))
        .separator();
    let target = location.clone();
    let join = i18n::display("component.instance_action_bar.join");
    menu = menu.item(titled(join, &icons::ROCKET, usable, move |s, tx| {
        crate::features::invites::launch(s, &target, tx);
    }));
    if usable {
        menu = launch_entries(s, k, menu, &location);
    }
    let target = location.clone();
    menu = menu
        .item(item("dialog.user.info.self_invite_tooltip", &icons::LOG_IN, usable, move |s, _tx| {
            self_invite(s, &target);
        }))
        .separator();
    let marked = |name: &str, action: &str| {
        let label = i18n::display(name);
        if recent(s, &user, action) {
            format!("{label} · {}", i18n::t("ui.profile.sent_recently", "sent recently"))
        } else {
            label
        }
    };
    let (u, at) = (user.clone(), invite.clone().unwrap_or_default());
    let label = marked("dialog.user.actions.invite", "Invite");
    menu = menu.item(titled(label, &icons::SEND, invite.is_some(), move |s, _tx| {
        confirm_invite(s, &at, &u);
    }));
    let (u, n) = args();
    menu = menu.item(item(
        "dialog.invite_message.header",
        &icons::MESSAGE_CIRCLE,
        invite.is_some(),
        move |s, tx| crate::features::invites::invite_with_message(s, &u, &n, tx),
    ));
    let (u, n) = args();
    let label = marked("dialog.user.actions.request_invite", "Request Invite");
    menu = menu.item(titled(label, &icons::MAIL, online, move |s, tx| {
        crate::features::invites::request_invite(s, &u, &n, false, tx);
    }));
    let (u, n) = args();
    menu = menu.item(item(
        "dialog.invite_request_message.header",
        &icons::MESSAGE_SQUARE_TEXT,
        online,
        move |s, tx| crate::features::invites::request_invite(s, &u, &n, true, tx),
    ));
    let (u, n) = args();
    menu.item(item("dialog.user.actions.send_boop", &icons::HAND, true, move |s, tx| {
        crate::features::invites::boop(s, &u, &n, tx);
    }))
}

fn confirm_invite(s: &mut State, location: &str, user_id: &str) {
    let name = s.store.roster.friends.get(user_id).map(|f| f.name.clone()).unwrap_or_default();
    let (location, user) = (location.to_owned(), user_id.to_owned());
    s.ui.confirm = Some(crate::ui::Confirm::new(
        i18n::display("component.friends_sidebar.modal.send_invite"),
        name,
        i18n::display("component.friends_sidebar.modal.invite"),
        move |s, tx| {
            crate::features::invites::invite_to_instance(s, &location, vec![user.clone()], tx);
        },
    ));
}

/// The menu of an instance: a shared-room heading or a group's room.
fn instance(s: &State, k: &Kit, mut menu: Menu, location: &str) -> Menu {
    let parsed = parse_location(location);
    let usable = can_self_invite(s, location);
    let title = super::text::world_name(s, location);
    let world = parsed.world_id.clone();
    menu = menu
        .item(titled(i18n::t("ui.dock.view_world", "View world"), &icons::GLOBE, true, move |s, tx| {
            crate::shell::inspect(s, Entity::World, &world, &title, tx);
        }))
        .separator();
    let target = location.to_owned();
    let join = i18n::display("component.instance_action_bar.join");
    menu = menu.item(titled(join, &icons::ROCKET, usable, move |s, tx| {
        crate::features::invites::launch(s, &target, tx);
    }));
    if usable {
        menu = launch_entries(s, k, menu, location);
    }
    let target = location.to_owned();
    menu = menu.item(item("dialog.launch.self_invite", &icons::LOG_IN, usable, move |s, _tx| {
        self_invite(s, &target);
    }));
    if let Some(group) = parsed.group_id.clone() {
        let id = group.clone();
        menu = menu.separator().item(titled(
            i18n::t("ui.dock.view_group", "View group"),
            &icons::BOXES,
            true,
            move |s, tx| crate::shell::inspect(s, Entity::Group, &id, &group, tx),
        ));
    }
    menu
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(Context { target, at }) = slice::read(s, |sh| sh.context.clone()) else { return };
    match &target {
        Target::Friend(id) => {
            super::self_menu::at("shell-friend-menu", at, k, layer, |menu| friend(s, k, menu, id));
        }
        Target::Myself => super::self_menu::at("shell-me-menu", at, k, layer, |menu| fill(s, menu)),
        Target::Instance(location) => {
            super::self_menu::at("shell-instance-menu", at, k, layer, |menu| instance(s, k, menu, location));
        }
        Target::Tab(id) => {
            let id = id.clone();
            super::self_menu::at("shell-tab-menu", at, k, layer, |menu| super::tabs::menu(s, menu, &id));
        }
        Target::Nav(key) => crate::shell::nav::context_menu(s, k, layer, key, at),
        Target::Inbox => crate::shell::topbar::inbox_menu(k, layer, at),
        Target::StatusBar | Target::Chatbox | Target::Widget => {
            crate::shell::status::context_menu(s, k, layer, &target, at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::invites::config::with_action;
    use crate::store::Session;

    /// What the invite dialogs write is what the friend menu's clock reads.
    #[test]
    fn a_recent_action_is_read_back() {
        let mut s = State::default();
        s.store.session = Some(Session { user_id: "usr_me".to_owned(), ..Session::default() });
        crate::shell::set_config(&mut s, "recentActionCooldownEnabled", "true");
        let now = crate::shell::sync::now_ms();
        let row = with_action("", "usr_me:usr_b:Request Invite".to_owned(), now);
        let row = with_action(&row, "usr_me:usr_c:Invite".to_owned(), now - 2 * 3_600_000);
        crate::shell::set_config(&mut s, "VRCX_recentActions", row);
        assert!(recent(&s, "usr_b", "Request Invite"));
        assert!(!recent(&s, "usr_b", "Invite"));
        assert!(!recent(&s, "usr_c", "Invite"), "past the hour");
    }
}
