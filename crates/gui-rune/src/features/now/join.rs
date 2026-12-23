//! Getting somewhere, or getting someone here: who may do what, and the calls.

use rune::Tx;
use vrcx_0_application::game::{InstanceLaunchInput, InstanceLaunchMode, InstanceLaunchOutcome};

use crate::features::invites;
use crate::i18n;
use crate::location::{is_real_instance, parse_location};
use crate::state::State;
use crate::ui::Confirm;

/// Whether I can invite myself to `location` (React's `checkCanInviteSelf`).
pub fn can_join(location: &str, me: &str, is_friend: impl Fn(&str) -> bool) -> bool {
    if !is_real_instance(location) {
        return false;
    }
    let parsed = parse_location(location);
    if parsed.world_id.is_empty() || parsed.instance_id.is_empty() {
        return false;
    }
    if parsed.user_id.as_deref() == Some(me) {
        return true;
    }
    match parsed.access_type.as_str() {
        "invite" | "invite+" => false,
        "friends" => parsed.user_id.as_deref().is_some_and(is_friend),
        _ => true,
    }
}

pub fn can_join_here(s: &State, location: &str) -> bool {
    can_join(location, s.store.me(), |id| s.store.roster.friends.contains_key(id))
}

/// The instance an invite from me would name.
pub fn invite_location(s: &State) -> String {
    let location = super::live::my_location(s);
    if is_real_instance(&location) {
        location
    } else {
        String::new()
    }
}

/// Whether VRChat lets me invite others to `here` (React's `checkCanInvite`).
pub fn can_invite(here: &str, me: &str) -> bool {
    if !is_real_instance(here) {
        return false;
    }
    let parsed = parse_location(here);
    !parsed.instance_id.is_empty()
        && (matches!(parsed.access_type.as_str(), "public" | "group")
            || parsed.user_id.as_deref() == Some(me)
            || !matches!(parsed.access_type.as_str(), "invite" | "friends"))
}

pub fn can_boop(s: &State) -> bool {
    s.store
        .session
        .as_ref()
        .and_then(|session| session.user.get("isBoopingEnabled"))
        .and_then(serde_json::Value::as_bool)
        == Some(true)
}

/// Opens the launch dialog for `location`.
pub fn launch(s: &mut State, location: &str, tx: &mut Tx) {
    invites::launch(s, location, tx);
}

fn run(s: &mut State, location: &str, mode: InstanceLaunchMode) {
    let parsed = parse_location(location);
    if !parsed.is_real_instance || parsed.instance_id.is_empty() {
        return;
    }
    let input = InstanceLaunchInput {
        location: format!("{}:{}", parsed.world_id, parsed.instance_id),
        short_name: parsed.short_name,
        mode,
    };
    s.backend.call(
        "app__vrchat_instance_join",
        move |host| async move { host.instance_launch().join(input).await },
        |s, result, _| match result {
            Ok(InstanceLaunchOutcome::Opened) => s.ui.toasts.success(i18n::display(
                "dialog.instance.success.vrchat_launch_request_sent",
            )),
            Ok(InstanceLaunchOutcome::SelfInvited) => {
                s.ui.toasts.success(i18n::display("message.invite.self_sent"));
            }
            Ok(outcome) => s.ui.toasts.error(failure(&outcome)),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn failure(outcome: &InstanceLaunchOutcome) -> String {
    serde_json::to_value(outcome)
        .ok()
        .and_then(|value| value.get("reason")?.as_str().map(str::to_owned))
        .filter(|reason| !reason.is_empty())
        .unwrap_or_else(|| {
            i18n::display("dialog.instance.error.unable_to_open_this_instance_in_vrchat")
        })
}

pub fn open_in_game(s: &mut State, location: &str) {
    run(s, location, InstanceLaunchMode::OpenOnly);
}

pub fn self_invite(s: &mut State, location: &str) {
    run(s, location, InstanceLaunchMode::SelfInviteOnly);
}

/// Invites a friend to where I am, after asking.
pub fn invite(s: &mut State, user_id: &str, name: &str) {
    let here = invite_location(s);
    if here.is_empty() {
        s.ui.toasts.error(i18n::display(
            "view.friend_list.error.cannot_invite_no_current_vrchat_location_is_available",
        ));
        return;
    }
    if !can_invite(&here, s.store.me()) {
        s.ui.toasts.error(i18n::display(
            "view.friend_list.error.cannot_invite_from_the_current_instance_type",
        ));
        return;
    }
    let user_id = user_id.to_owned();
    s.ui.confirm = Some(Confirm::new(
        i18n::display("view.friends.modal.send_invite"),
        name.to_owned(),
        i18n::display("view.friends.modal.invite"),
        move |s, tx| invites::invite_to_instance(s, &here, vec![user_id.clone()], tx),
    ));
}

/// Asks for an invite, after the same question the web asked.
pub fn request_invite(s: &mut State, user_id: &str, name: &str) {
    let (user_id, name) = (user_id.to_owned(), name.to_owned());
    s.ui.confirm = Some(Confirm::new(
        i18n::display("common.friend_action.request_invite_title"),
        name.clone(),
        crate::features::now::labels::request_invite("common.friend_action.request_invite_confirm"),
        move |s, tx| invites::request_invite(s, &user_id, &name, false, tx),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_only_instances_offer_no_join_unless_they_are_mine() {
        let me = "usr_me";
        let none = |_: &str| false;
        assert!(can_join("wrld_a:1~region(eu)", me, none));
        assert!(!can_join("wrld_a:1~private(usr_b)", me, none));
        assert!(can_join("wrld_a:1~private(usr_me)", me, none));
        assert!(!can_join("wrld_a:1~friends(usr_b)", me, none));
        assert!(can_join("wrld_a:1~friends(usr_b)", me, |id| id == "usr_b"));
        assert!(!can_join("private", me, none));
    }

    #[test]
    fn friends_only_instances_of_others_cannot_be_invited_into() {
        assert!(can_invite("wrld_a:1", "usr_me"));
        assert!(!can_invite("wrld_a:1~friends(usr_b)", "usr_me"));
        assert!(can_invite("wrld_a:1~friends(usr_me)", "usr_me"));
        assert!(can_invite("wrld_a:1~hidden(usr_b)", "usr_me"));
    }
}
