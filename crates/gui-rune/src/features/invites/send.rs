//! The requests that reach VRChat: instance invites and invite requests.

use std::sync::Arc;

use rune::Tx;
use vrcx_0_application::social::{
    InstanceInviteBatchInput, NotificationActionStatus, NotificationInstanceInviteInput,
};
use vrcx_0_contracts::vrchat_requests::RequestInviteRequest;
use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use crate::backend::Host;
use crate::i18n;
use crate::state::State;

use super::templates::MessageKind;
use super::{common, compose, config, invite, Picked, Use};

/// The world's name, or its id when VRChat will not say.
pub(super) async fn world_name(host: &Host, world_id: &str) -> String {
    let input = WorldGetInput { world_id: world_id.to_owned(), force: false, full: false };
    common::vrchat_json(host.local_data().world_get(input).await)
        .ok()
        .map(|world| common::field(&world, "name"))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| world_id.to_owned())
}

/// Invites everyone in `user_ids`, and reports who could not be invited.
pub(super) fn batch(
    s: &mut State,
    location: String,
    short_name: String,
    world: String,
    user_ids: Vec<String>,
    _tx: &mut Tx,
) {
    let Some(parsed) = common::concrete(&location) else { return };
    let dialog = s.features.invites.invite.as_ref().map(|dialog| dialog.generation);
    let tag = if parsed.tag.is_empty() { location } else { parsed.tag.clone() };
    let short_name = if short_name.is_empty() { parsed.short_name } else { short_name };
    let world_id = parsed.world_id;
    s.backend.call(
        "app__instance_invite_batch",
        move |host| async move {
            let world_name =
                if world.is_empty() { world_name(&host, &world_id).await } else { world };
            host.send_instance_invites_batch(InstanceInviteBatchInput {
                receiver_user_ids: user_ids,
                location: tag,
                short_name,
                world_name,
            })
            .await
        },
        move |s, result, _tx| match result {
            Ok(batch) => {
                let failed: Vec<(String, String)> = batch
                    .items
                    .iter()
                    .filter(|item| {
                        item.state == vrcx_0_application::social::InstanceInviteItemState::Failed
                    })
                    .map(|item| (item.receiver_user_id.clone(), item.message.clone()))
                    .collect();
                report(s, batch.succeeded as usize, &failed);
                // React marks an invite sent straight to someone, not the picker's.
                if dialog.is_none() {
                    for item in &batch.items {
                        if !failed.iter().any(|(id, _)| *id == item.receiver_user_id) {
                            config::recent_action(s, &item.receiver_user_id, "Invite");
                        }
                    }
                }
                invite::sent(s, dialog, failed.into_iter().map(|(id, _)| id).collect());
            }
            Err(error) => {
                s.ui.toasts.error(error);
                invite::stopped(s, dialog);
            }
        },
    );
}

fn report(s: &mut State, sent: usize, failed: &[(String, String)]) {
    if sent == 1 {
        s.ui.toasts.success(i18n::display("message.invite.sent"));
    } else if sent > 1 {
        s.ui.toasts.success(i18n::display_with(
            "dialog.instance_invite.toast.sent_value_invites",
            &[("value", &sent.to_string())],
        ));
    }
    match failed {
        [] => {}
        [(_, message)] => s.ui.toasts.error(message.clone()),
        many => s.ui.toasts.error(i18n::display_with(
            "dialog.instance_invite.toast.failed_to_send_value_invites",
            &[("value", &many.len().to_string())],
        )),
    }
}

/// One invite with a template and picture, standing where the user is now.
pub(super) fn invite_with_message(s: &mut State, user_id: &str, name: &str, tx: &mut Tx) {
    let location = common::current_location(s);
    if common::concrete(&location).is_none() {
        s.ui.toasts.error(i18n::display(
            "dialog.invite.error.cannot_invite_location_is_not_a_concrete_instance",
        ));
        return;
    }
    let user_id = user_id.to_owned();
    let on_use: Use = Arc::new(move |s, picked, _tx| {
        invite_one(s, &user_id, &location, picked);
    });
    compose::open(s, MessageKind::Message, name, true, on_use, tx);
}

fn invite_one(s: &mut State, user_id: &str, location: &str, picked: Picked) {
    let Some(parsed) = common::concrete(location) else { return };
    let (receiver, tag) = (user_id.to_owned(), parsed.tag.clone());
    let world_id = parsed.world_id;
    let user_id = user_id.to_owned();
    s.backend.call(
        "app__notification_instance_invite_send",
        move |host| async move {
            let world_name = world_name(&host, &world_id).await;
            let outcome = host
                .social()
                .send_instance_invite_notification(NotificationInstanceInviteInput {
                    endpoint: String::new(),
                    receiver_user_id: receiver,
                    instance_id: tag,
                    world_id,
                    world_name,
                    message_slot: Some(picked.slot),
                    image_data: picked.image,
                    rsvp: Some(true),
                })
                .await
                .map_err(|error| error.to_string())?;
            host.refresh_tray_notification();
            if outcome.status == NotificationActionStatus::RemoteFailed {
                return Err(outcome
                    .remote_error
                    .unwrap_or_else(|| "VRChat notification request failed".to_owned()));
            }
            Ok::<_, String>(())
        },
        move |s, result, _tx| {
            if result.is_ok() {
                s.ui.toasts.success(i18n::display("message.invite.sent"));
                config::recent_action(s, &user_id, "Invite Message");
            }
            compose::finished(s, result);
        },
    );
}

pub(super) fn request_invite(
    s: &mut State,
    user_id: &str,
    name: &str,
    with_message: bool,
    tx: &mut Tx,
) {
    let user_id = user_id.to_owned();
    if with_message {
        let on_use: Use = Arc::new(move |s, picked, _tx| {
            send_request(s, user_id.clone(), Some(picked));
        });
        compose::open(s, MessageKind::Request, name, true, on_use, tx);
    } else {
        send_request(s, user_id, None);
    }
}

fn send_request(s: &mut State, user_id: String, picked: Option<Picked>) {
    let receiver = user_id.clone();
    let from_dialog = picked.is_some();
    let slot = picked.as_ref().map(|picked| picked.slot);
    let image = picked.map(|picked| picked.image).unwrap_or_default();
    s.backend.call(
        "app__vrchat_request_invite_send",
        move |host| async move {
            let params = RequestInviteRequest { request_slot: slot };
            let remote = host.vrchat_remote();
            let response = if image.is_empty() {
                remote.request_invite(receiver, params).await
            } else {
                remote.request_invite_photo(receiver, params, image).await
            };
            common::vrchat_json(response).map(|_| ())
        },
        move |s, result, _tx| {
            match &result {
                Ok(()) => {
                    s.ui.toasts.success(i18n::display("common.friend_action.invite_request_sent"));
                    let action =
                        if from_dialog { "Request Invite Message" } else { "Request Invite" };
                    config::recent_action(s, &user_id, action);
                }
                Err(error) if !from_dialog => s.ui.toasts.error(error.clone()),
                Err(_) => {}
            }
            if from_dialog {
                compose::finished(s, result);
            }
        },
    );
}
