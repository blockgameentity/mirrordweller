//! What a row lets you do with its person and its place.

use rune::Tx;
use vrcx_0_application::game::{InstanceLaunchInput, InstanceLaunchMode, InstanceLaunchOutcome};

use super::control;
use super::prefs;
use crate::entitydialog::Kind;
use crate::features::invites;
use crate::location::{is_real_instance, parse_location};
use crate::state::State;
use crate::{i18n, shell};

pub fn open_person(s: &mut State, user_id: &str, name: &str, tx: &mut Tx) {
    if !user_id.is_empty() {
        shell::inspect(s, Kind::User, user_id, name, tx);
    }
}

pub fn open_world(s: &mut State, location: &str, name: &str, tx: &mut Tx) {
    let parsed = parse_location(location);
    if parsed.world_id.is_empty()
        || (!s.features.feed.prefs.show_age_gated && parsed.age_gate)
    {
        return;
    }
    let title = if name.is_empty() { i18n::t("ui.feed.a_world", "a world") } else { name.to_owned() };
    // With an instance, the world panel opens on that room.
    let target = if parsed.instance_id.is_empty() { &parsed.world_id } else { &parsed.tag };
    shell::inspect(s, Kind::World, target, &title, tx);
}

pub fn open_group(s: &mut State, location: &str, name: &str, tx: &mut Tx) {
    if let Some(id) = parse_location(location).group_id {
        let title = if name.is_empty() { i18n::display("dialog.new_instance.access_type_group") } else { name.to_owned() };
        shell::inspect(s, Kind::Group, &id, &title, tx);
    }
}

/// Where a person is now, when it is an instance one can go to.
pub fn current_location(s: &State, user_id: &str) -> Option<String> {
    let location = s.store.roster.friends.get(user_id)?.instance()?.to_owned();
    let parsed = parse_location(&location);
    (is_real_instance(&location) && !parsed.world_id.is_empty()).then_some(location)
}

/// Whether the signed-in account can let itself into `location`.
pub fn can_self_invite(s: &State, location: &str) -> bool {
    let parsed = parse_location(location);
    if !is_real_instance(location) || parsed.instance_id.is_empty() {
        return false;
    }
    let me = s.store.me();
    match parsed.access_type.as_str() {
        "friends" | "invite" | "invite+" => {
            let owner = parsed.user_id.as_deref().unwrap_or_default();
            owner == me || s.store.roster.friends.contains_key(owner)
        }
        _ => true,
    }
}

fn self_invite_input(location: &str) -> Option<InstanceLaunchInput> {
    let parsed = parse_location(location);
    (is_real_instance(location) && !parsed.instance_id.is_empty()).then(|| InstanceLaunchInput {
        location: format!("{}:{}", parsed.world_id, parsed.instance_id),
        // Some instances only let in a caller who names them by this.
        short_name: parsed.short_name,
        mode: InstanceLaunchMode::SelfInviteOnly,
    })
}

pub fn self_invite(s: &mut State, location: &str, _tx: &mut Tx) {
    let Some(input) = self_invite_input(location) else { return };
    s.backend.call(
        "app__vrchat_instance_join",
        move |host| async move { host.instance_launch().join(input).await },
        |s, result, _| match result {
            Ok(InstanceLaunchOutcome::Failed { reason }) => s.ui.toasts.error(reason),
            Ok(_) => s.ui.toasts.success(i18n::display("message.invite.self_sent")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Where an invitation would point, when the signed-in user may send one.
pub fn my_location(s: &State) -> Option<String> {
    let here = invites::current_location(s);
    let parsed = invites::concrete(&here)?;
    // Standing in an instance, anyone may invite to it unless it is private to its owner.
    let mine = parsed.user_id.as_deref() == Some(s.store.me());
    let open = !matches!(parsed.access_type.as_str(), "invite" | "friends");
    (mine || open).then_some(here)
}

/// Asks, then invites a person to where the signed-in user is.
pub fn ask_invite(s: &mut State, user_id: &str, name: &str) {
    let Some(here) = my_location(s) else {
        s.ui.toasts.error(i18n::display(
            "view.feed.error.cannot_invite_no_current_vrchat_location_is_available",
        ));
        return;
    };
    let id = user_id.to_owned();
    s.ui.confirm = Some(crate::ui::Confirm::new(
        i18n::display("view.feed.modal.send_invite"),
        name.to_owned(),
        i18n::display("view.feed.modal.invite"),
        move |s, tx| invites::invite_to_instance(s, &here, vec![id.clone()], tx),
    ));
}

pub fn can_boop(s: &State) -> bool {
    s.store
        .session
        .as_ref()
        .is_some_and(|session| session.user["isBoopingEnabled"].as_bool() == Some(true))
}

pub fn is_hidden(s: &State, user_id: &str) -> bool {
    s.features.feed.prefs.hidden_users.iter().any(|id| id == user_id)
}

pub fn toggle_hidden(s: &mut State, user_id: &str) {
    let list = &mut s.features.feed.prefs.hidden_users;
    match list.iter().position(|id| id == user_id) {
        Some(index) => {
            list.remove(index);
        }
        None => list.push(user_id.to_owned()),
    }
    prefs::save_hidden(s);
    control::reload(s);
}

pub fn copy(s: &mut State, text: &str, what: &str, tx: &mut Tx) {
    tx.copy(text.to_owned());
    s.ui.toasts.success(i18n::display_with(
        "view.feed.dynamic.value_copied",
        &[("value", what)],
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_self_invite_carries_the_short_name_apart_from_the_instance() {
        let input = self_invite_input("wrld_1:2~region(eu)&shortName=abcd1234").unwrap();
        assert_eq!(input.location, "wrld_1:2~region(eu)");
        assert_eq!(input.short_name, "abcd1234");
        assert!(self_invite_input("wrld_1").is_none());
        assert!(self_invite_input("private").is_none());
    }
}
