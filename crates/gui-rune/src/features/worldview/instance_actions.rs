//! What can be done with one room.

use vrcx_0_application::game::{InstanceLaunchInput, InstanceLaunchMode, InstanceLaunchOutcome};

use super::model::answer;
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::Confirm;

/// Opens the room in the running game, or sends an invite to myself.
pub fn launch(s: &mut State, location: &str, mode: InstanceLaunchMode) {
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
            Ok(InstanceLaunchOutcome::Failed { reason }) => s.ui.toasts.error(reason),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn refresh(s: &mut State, location: String) {
    super::instance_data::detail(s, location);
    s.ui.toasts.success(i18n::display("dialog.instance.success.instance_refreshed"));
}

/// Names the room, or clears its name when `name` is empty.
pub fn rename(s: &mut State, location: String, name: &str) {
    let name = name.trim().to_owned();
    let sent = (!name.is_empty()).then_some(name);
    let room = location.clone();
    s.backend.call(
        "app__vrchat_instance_display_name_set",
        move |host| async move { host.vrchat_remote().instance_display_name(room, sent).await },
        move |s, result, _| match result.and_then(|r| answer(r.status, &r.data)) {
            Ok(_) => {
                s.ui.toasts.success(i18n::display("component.instance_action_bar.rename.renamed"));
                super::instance_data::detail(s, location);
            }
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("component.instance_action_bar.rename.failed")
            )),
        },
    );
}

/// Ties the room to a group event, or unties it.
pub fn link_event(s: &mut State, location: String, event: Option<String>) {
    let done = if event.is_some() {
        "component.instance_action_bar.calendar_link.linked"
    } else {
        "component.instance_action_bar.calendar_link.unlinked"
    };
    let room = location.clone();
    s.backend.call(
        "app__vrchat_instance_calendar_link",
        move |host| async move { host.vrchat_remote().instance_calendar_link(room, event).await },
        move |s, result, _| match result.and_then(|r| answer(r.status, &r.data)) {
            Ok(_) => {
                s.ui.toasts.success(i18n::display(done));
                super::instance_data::detail(s, location);
            }
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("component.instance_action_bar.calendar_link.failed")
            )),
        },
    );
}

pub fn ask_close(s: &mut State, location: String) {
    let confirm = Confirm::new(
        i18n::display("component.instance_action_bar.modal.close_instance"),
        i18n::display("confirm.close_instance"),
        i18n::display("dialog.instance.action.close_instance"),
        move |s, _| {
            let (room, again) = (location.clone(), location.clone());
            s.backend.call(
                "app__vrchat_instance_close",
                move |host| async move { host.vrchat_remote().instance_close(room, false).await },
                move |s, result, _| match result.and_then(|r| answer(r.status, &r.data)) {
                    Ok(_) => {
                        s.ui.toasts.success(i18n::display("dialog.instance.label.instance_closed"));
                        super::instance_data::detail(s, again);
                        super::load::refresh(s);
                    }
                    Err(error) => s.ui.toasts.error(format!(
                        "{}: {error}",
                        i18n::display("component.instance_action_bar.toast.failed_to_close_instance")
                    )),
                },
            );
        },
    );
    s.ui.confirm = Some(confirm.danger());
}
