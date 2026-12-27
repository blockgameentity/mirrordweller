//! The answers that go to VRChat.

use std::future::Future;
use std::sync::Arc;

use rune::Tx;
use serde_json::Value;
use vrcx_0_application::social::{
    NotificationActionOutcome, NotificationActionStatus, NotificationHideExpireInput,
    NotificationInviteResponseInput, NotificationRequestInviteAcceptInput,
    NotificationRespondInput, NotificationTarget, SocialFriendRequestAcceptInput,
};
use vrcx_0_core::OwnerId;
use vrcx_0_core::json::RawJson;

use crate::backend::Host;
use crate::features::invites::{self, MessageKind, Picked};
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

use super::load;
use super::model::{Note, Response};
use super::ops::{find, finish_mark_all, open_link, step, type_label};

fn target(note: Note) -> NotificationTarget {
    NotificationTarget {
        id: note.id(),
        version: note.version(),
        notification_type: note.kind(),
        sender_user_id: note.sender_id(),
    }
}

/// Who is acting, and where the account lives.
fn session(s: &State) -> (OwnerId, String) {
    let endpoint = s.store.session.as_ref().map(|it| it.endpoint.clone()).unwrap_or_default();
    (OwnerId::new(s.store.me().to_owned()), endpoint)
}

fn applied(host: &Host, outcome: NotificationActionOutcome) -> Result<(), String> {
    host.refresh_tray_notification();
    match outcome.status {
        NotificationActionStatus::RemoteFailed => Err(outcome
            .remote_error
            .unwrap_or_else(|| "VRChat notification request failed".to_owned())),
        NotificationActionStatus::RemoteOkLocalFailed => Err(outcome
            .local_error
            .unwrap_or_else(|| "Notification local update failed.".to_owned())),
        _ => Ok(()),
    }
}

/// Runs one answer for a row, once at a time, then reads the list again.
fn answer<Fut>(
    s: &mut State,
    id: &str,
    name: &'static str,
    done: String,
    work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
) where
    Fut: Future<Output = Result<(), String>> + Send + 'static,
{
    let id = id.to_owned();
    if !s.features.inbox.pending.insert(id.clone()) {
        return;
    }
    s.backend.call(name, work, move |s, result, _tx| {
        s.features.inbox.pending.remove(&id);
        match result {
            Ok(()) if done.is_empty() => {}
            Ok(()) => s.ui.toasts.success(done),
            Err(error) => s.ui.toasts.error(error),
        }
        load::load(s);
    });
}

fn who(note: Note) -> String {
    let name = note.str("senderUsername");
    if name.is_empty() { note.sender_name() } else { name }
}

pub(super) fn accept_friend(s: &mut State, id: &str) {
    let Some(row) = find(s, id) else { return };
    let note = Note(&row);
    let (notification_id, target_user_id, target_display_name) =
        (note.id(), note.sender_id(), who(note));
    let detail = format!(
        "{} {}",
        i18n::display_with(
            "view.notifications.dynamic.accept_the_friend_request_from_value",
            &[("value", &who(note))],
        ),
        i18n::display("view.notifications.modal.accept_friend_request_consequence"),
    );
    let id = note.id();
    s.ui.confirm = Some(Confirm::new(
        i18n::display("view.notifications.modal.accept_friend_request"),
        detail,
        i18n::display("view.notification.actions.accept"),
        move |s: &mut State, _tx| {
            let input = SocialFriendRequestAcceptInput {
                notification_id: notification_id.clone(),
                target_user_id: target_user_id.clone(),
                target_display_name: target_display_name.clone(),
            };
            answer(
                s,
                &id,
                "app__social_friend_request_notification_accept",
                i18n::display("view.notification.success.friend_request_accepted"),
                move |host| async move {
                    let output = host
                        .social()
                        .accept_friend_request_notification(input)
                        .await
                        .map_err(|error| error.to_string())?;
                    let json = serde_json::to_value(output).map_err(|error| error.to_string())?;
                    if json["outcome"]["status"] == "remoteOkLocalFailed" {
                        return Err(i18n::display(
                            "dialog.user.toast.applied_on_vrchat_but_local_update_failed",
                        ));
                    }
                    Ok(())
                },
            );
        },
    ));
}

/// Goes where an invite points.
pub(super) fn join(s: &mut State, id: &str, tx: &mut Tx) {
    let Some(row) = find(s, id) else { return };
    let Some((location, _)) = Note(&row).place() else { return };
    invites::join(s, &location, tx);
    super::ops::mark_seen(s, id);
}

/// Declines, or ignores a friend request. An invitation is declined at once, and
/// so is a notice put away that asked for nothing.
pub(super) fn hide(s: &mut State, id: &str) {
    let Some(row) = find(s, id) else { return };
    let note = Note(&row);
    let friend = note.kind() == "friendRequest";
    let (title, detail, yes, done) = if friend {
        (
            i18n::display("view.notifications.modal.ignore_friend_request"),
            i18n::display("view.notifications.modal.ignore_friend_request_consequence"),
            i18n::display("view.notifications.modal.ignore"),
            "view.notification.success.friend_request_ignored",
        )
    } else {
        let detail = format!(
            "{} {}",
            i18n::display_with(
                "view.notifications.dynamic.decline_the_value_notification",
                &[("value", &type_label(&note.kind()))],
            ),
            i18n::display("view.notifications.modal.decline_notification_consequence"),
        );
        (
            i18n::display("view.notifications.modal.decline_notification"),
            detail,
            i18n::display("view.notifications.modal.decline"),
            "view.notification.success.notification_declined",
        )
    };
    let asks = crate::notifications::awaits_answer(&note.kind());
    let at_once = !asks || crate::notifications::is_invite_type(Some(&note.kind()));
    let done = if asks { done } else { "view.notification.success.notification_response_sent" };
    let target = target(note);
    if at_once {
        decline(s, target, done);
        return;
    }
    let confirm = Confirm::new(title, detail, yes, move |s: &mut State, _tx| {
        decline(s, target.clone(), done);
    });
    s.ui.confirm = Some(if friend { confirm } else { confirm.danger() });
}

fn decline(s: &mut State, target: NotificationTarget, done: &'static str) {
    let (owner_user_id, endpoint) = session(s);
    let id = target.id.clone();
    let input = NotificationHideExpireInput { owner_user_id, endpoint, target };
    answer(s, &id, "app__notification_hide_and_expire", i18n::display(done), |host| async move {
        let outcome = host
            .social()
            .hide_and_expire_notification(input)
            .await
            .map_err(|error| error.to_string())?;
        applied(&host, outcome)
    });
}

/// Whether the current instance can be offered to someone who asked.
pub(super) fn can_invite_here(s: &State) -> bool {
    let here = invites::current_location(s);
    !here.is_empty() && invites::may_invite(s, &here)
}

pub(super) fn send_invite(s: &mut State, id: &str) {
    let Some(row) = find(s, id) else { return };
    let note = Note(&row);
    let here = invites::current_location(s);
    let refused = if here.is_empty() {
        Some("view.notification.error.cannot_invite_no_current_vrchat_location_is_available")
    } else if !can_invite_here(s) {
        Some("view.notification.error.cannot_invite_from_the_current_instance_type")
    } else {
        None
    };
    if let Some(key) = refused {
        s.ui.toasts.error(i18n::display(key));
        return;
    }
    let Some(parsed) = invites::concrete(&here) else {
        s.ui.toasts.error(i18n::display(
            "view.notification.error.cannot_invite_current_location_is_not_a_concrete_instance",
        ));
        return;
    };
    let (target, world_id) = (target(note), parsed.world_id);
    let name = who(note);
    let detail = format!(
        "{} {}",
        i18n::display_with("view.notifications.dynamic.send_an_invite_to_value", &[("value", &name)]),
        i18n::display("view.notifications.modal.send_invite_consequence"),
    );
    s.ui.confirm = Some(Confirm::new(
        i18n::display("view.notifications.modal.send_invite"),
        detail,
        i18n::display("view.notification.actions.invite"),
        move |s: &mut State, _tx| {
            let (owner_user_id, endpoint) = session(s);
            let id = target.id.clone();
            let input = NotificationRequestInviteAcceptInput {
                owner_user_id,
                endpoint,
                target: target.clone(),
                instance_id: here.clone(),
                world_id: world_id.clone(),
            };
            let done = i18n::display("message.invite.sent");
            answer(s, &id, "app__notification_request_invite_accept", done, |host| async move {
                let outcome = host
                    .social()
                    .accept_request_invite_notification(input)
                    .await
                    .map_err(|error| error.to_string())?;
                applied(&host, outcome)
            });
        },
    ));
}

/// Answers an invite or invite request with a message template and picture.
pub(super) fn decline_with_message(s: &mut State, id: &str, request: bool, tx: &mut Tx) {
    let Some(row) = find(s, id) else { return };
    let note = Note(&row);
    if s.store.me().is_empty() {
        s.ui.toasts.error(i18n::display(
            "view.notification.error.cannot_send_invite_response_no_current_user_session_is_available",
        ));
        return;
    }
    let kind = if request { MessageKind::RequestResponse } else { MessageKind::Response };
    let target = target(note);
    let photo = invites::supporter(s);
    let on_use = move |s: &mut State, picked: Picked, _tx: &mut Tx| {
        let (owner_user_id, endpoint) = session(s);
        let sent_photo = !picked.image.is_empty();
        let input = NotificationInviteResponseInput {
            owner_user_id,
            endpoint,
            target: target.clone(),
            response_slot: picked.slot,
            image_data: picked.image,
        };
        s.backend.call(
            "app__notification_invite_response_send",
            move |host| async move {
                let outcome = host
                    .social()
                    .send_invite_response_notification(input)
                    .await
                    .map_err(|error| error.to_string())?;
                applied(&host, outcome)
            },
            move |s, result, _tx| {
                let sent = result.is_ok();
                invites::message_sent(s, result);
                if sent {
                    s.ui.toasts.success(i18n::display(if sent_photo {
                        "view.notifications.toast.invite_response_photo_sent"
                    } else {
                        "view.notifications.toast.invite_response_sent"
                    }));
                    load::load(s);
                }
            },
        );
    };
    invites::pick_message(s, kind, &who(note), photo, Arc::new(on_use), tx);
}

pub(super) fn reply_boop(s: &mut State, id: &str, tx: &mut Tx) {
    let Some(row) = find(s, id) else { return };
    let note = Note(&row);
    let (sender, name, target) = (note.sender_id(), who(note), target(note));
    invites::boop_back(s, &sender, &name, target, tx);
}

fn respond_input(s: &State, note: Note, response: Response) -> NotificationRespondInput {
    let (owner_user_id, endpoint) = session(s);
    let data = if response.data.is_null() { Value::String(String::new()) } else { response.data };
    NotificationRespondInput {
        owner_user_id,
        endpoint,
        target: target(note),
        response_type: response.kind,
        response_data: RawJson(data),
    }
}

async fn send_response(host: &Host, input: NotificationRespondInput) -> Result<(), String> {
    let outcome = host
        .social()
        .respond_and_expire_notification(input)
        .await
        .map_err(|error| error.to_string())?;
    applied(host, outcome)
}

pub(super) fn respond(s: &mut State, id: &str, response: Response, tx: &mut Tx) {
    let Some(row) = find(s, id) else { return };
    let note = Note(&row);
    if response.kind == "link" {
        open_link(s, response.data.as_str().unwrap_or(""), tx);
        return;
    }
    if note.kind() == "boop" && response.replies_to_boop() {
        reply_boop(s, id, tx);
        return;
    }
    let input = respond_input(s, note, response);
    let done = i18n::display("view.notification.success.notification_response_sent");
    answer(s, id, "app__notification_respond_and_expire", done, |host| async move {
        send_response(&host, input).await
    });
}

/// Sends the dismiss responses of "mark all" one by one, from the end of `left`.
pub(super) fn dismiss_next(s: &mut State, mut left: Vec<String>, mut fallback: Vec<String>) {
    let Some(id) = left.pop() else {
        finish_mark_all(s, fallback);
        return;
    };
    let now = load::now();
    let found = find(s, &id).and_then(|row| {
        let note = Note(&row);
        let response = note.dismiss_response()?;
        Some((respond_input(s, note, response), note.unseen(now)))
    });
    let Some((input, unseen)) = found else {
        step(s, 1);
        dismiss_next(s, left, fallback);
        return;
    };
    s.features.inbox.pending.insert(id.clone());
    s.backend.call(
        "app__notification_respond_and_expire",
        move |host| async move { send_response(&host, input).await },
        move |s, result, _tx| {
            s.features.inbox.pending.remove(&id);
            match result {
                Ok(()) => super::store::expire(&mut s.features.inbox.rows, &[id]),
                Err(_) if unseen => fallback.push(id),
                Err(_) => {
                    s.features.inbox.failed.insert(id);
                }
            }
            step(s, 1);
            dismiss_next(s, left, fallback);
        },
    );
}
