//! Friendship, invites and the small things: copy, open, avatar author.

use rune::Tx;
use serde_json::{Value, json};

use super::host::{change, input, json as to_json, load, say};
use super::model::{flag, text as field};
use super::head;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

pub(super) fn copy(s: &mut State, tx: &mut Tx, value: &str) {
    tx.copy(value.to_owned());
    s.ui.toasts.success(i18n::display("common.actions.copied"));
}

pub(super) fn open_link(s: &mut State, tx: &mut Tx, url: &str) {
    if url.is_empty() {
        return;
    }
    if let Err(error) = tx.open_url(url) {
        s.ui.toasts.error(error.to_string());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RequestState {
    pub incoming: bool,
    pub outgoing: bool,
}

pub(super) fn request_state(user: &Value) -> RequestState {
    let status = field(user, "friendRequestStatus").to_lowercase();
    RequestState {
        incoming: flag(user, "incomingRequest") || status.contains("incoming"),
        outgoing: flag(user, "outgoingRequest") || status.contains("outgoing"),
    }
}

/// The friend status endpoint knows about requests the user object does not.
pub(super) fn apply_friend_status(user: &mut Value, status: &Value) {
    let patch = json!({
        "incomingRequest": flag(status, "incomingRequest"),
        "outgoingRequest": flag(status, "outgoingRequest"),
    });
    super::model::merge(user, &patch);
    if flag(status, "isFriend") {
        super::model::merge(user, &json!({ "isFriend": true }));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Request {
    Send,
    Accept,
    Decline,
    Cancel,
}

impl Request {
    pub(super) fn label(self) -> String {
        i18n::display(match self {
            Self::Send => "dialog.user.actions.send_friend_request",
            Self::Accept => "dialog.user.actions.accept_friend_request",
            Self::Decline => "dialog.user.actions.decline_friend_request",
            Self::Cancel => "dialog.user.actions.cancel_friend_request",
        })
    }
}

/// The request's state after `action` worked.
fn settle(s: &mut State, action: Request) {
    s.features.profile.friend_status = Value::Null;
    let patch = json!({
        "isFriend": action == Request::Accept,
        "friendRequestStatus": if action == Request::Send { "outgoing" } else { "" },
        "incomingRequest": false,
        "outgoingRequest": action == Request::Send,
    });
    super::model::merge(&mut s.features.profile.user, &patch);
}

pub(super) fn ask_friend_request(s: &mut State, action: Request) {
    let label = action.label();
    let id = s.features.profile.id.clone();
    let mut confirm = Confirm::new(label.clone(), head::name(s), label, move |s, tx| {
        if s.features.profile.id == id {
            friend_request(s, action, tx);
        }
    });
    if matches!(action, Request::Decline | Request::Cancel) {
        confirm = confirm.danger();
    }
    s.ui.confirm = Some(confirm);
}

/// What happened: done, or the request had already gone.
enum Outcome {
    Done { local_failed: bool },
    Gone,
}

fn local_failed(outcome: &Value) -> bool {
    field(outcome, "status") == "remoteOkLocalFailed"
}

pub(super) const SENT_REQUEST: &str = "Send Friend Request";

fn friend_request(s: &mut State, action: Request, tx: &mut Tx) {
    let id = s.features.profile.id.clone();
    let name = field(&s.features.profile.user, "displayName").to_owned();
    let me = s.store.me().to_owned();
    let endpoint = s.store.session.as_ref().map(|m| m.endpoint.clone()).unwrap_or_default();
    let call = match action {
        Request::Send => "app__social_friend_request_send",
        Request::Accept => "app__social_friend_request_notification_accept",
        Request::Decline => "app__notification_hide_and_expire",
        Request::Cancel => "app__social_friend_request_cancel",
    };
    let _ = tx;
    change(
        s,
        call,
        String::new(),
        move |host| async move {
            let social = host.social();
            let target = json!({ "targetUserId": id, "targetDisplayName": name });
            match action {
                Request::Send => {
                    let query = input(target)?;
                    let out = to_json(social.send_friend_request(query).await)?;
                    Ok(Outcome::Done { local_failed: local_failed(&out) })
                }
                Request::Cancel => {
                    let query = input(target)?;
                    let out = to_json(social.cancel_friend_request(query).await)?;
                    Ok(Outcome::Done { local_failed: local_failed(&out) })
                }
                Request::Accept | Request::Decline => {
                    let query = input(json!({ "userId": me, "filters": ["friendRequest"] }))?;
                    let rows = to_json(host.local_data().notification_list_query(query))?;
                    let found = rows.as_array().and_then(|rows| {
                        rows.iter().find(|row| {
                            field(row, "type") == "friendRequest"
                                && !flag(row, "expired")
                                && field(row, "senderUserId") == id
                        })
                    });
                    let Some(found) = found else { return Ok(Outcome::Gone) };
                    if action == Request::Accept {
                        let query = input(json!({
                            "notificationId": field(found, "id"),
                            "targetUserId": id, "targetDisplayName": name,
                        }))?;
                        let out = to_json(social.accept_friend_request_notification(query).await)?;
                        if field(&out, "status") == "not-found" {
                            return Ok(Outcome::Gone);
                        }
                        let failed = out.get("outcome").is_some_and(local_failed);
                        Ok(Outcome::Done { local_failed: failed })
                    } else {
                        let query = input(json!({
                            "ownerUserId": me, "endpoint": endpoint,
                            "target": {
                                "id": field(found, "id"), "type": "friendRequest",
                                "senderUserId": id,
                            },
                        }))?;
                        social.hide_and_expire_notification(query).await.map_err(say)?;
                        Ok(Outcome::Done { local_failed: false })
                    }
                }
            }
        },
        move |s, outcome, _tx| match outcome {
            Outcome::Gone => {
                super::model::merge(
                    &mut s.features.profile.user,
                    &json!({ "friendRequestStatus": "", "incomingRequest": false,
                             "outgoingRequest": false }),
                );
                s.ui.toasts.info(i18n::display(
                    "dialog.user.empty.friend_request_is_no_longer_active",
                ));
            }
            Outcome::Done { local_failed } => {
                settle(s, action);
                if action == Request::Send {
                    super::prefs::record(s, SENT_REQUEST);
                }
                if local_failed {
                    s.ui.toasts.info(i18n::display(
                        "dialog.user.toast.applied_on_vrchat_but_local_update_failed",
                    ));
                } else {
                    s.ui.toasts.success(i18n::display(match action {
                        Request::Send => "dialog.user.toast.friend_request_sent",
                        Request::Accept => "dialog.user.toast.friend_request_accepted",
                        Request::Decline => "dialog.user.toast.friend_request_declined",
                        Request::Cancel => "dialog.user.toast.friend_request_cancelled",
                    }));
                }
            }
        },
    );
}

pub(super) fn ask_unfriend(s: &mut State) {
    let (id, name) = (s.features.profile.id.clone(), head::name(s));
    let detail = i18n::display_with("dialog.user.consequence.unfriend", &[("name", &name)]);
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("dialog.user.modal.unfriend_user"),
            detail,
            i18n::display("dialog.user.actions.unfriend"),
            move |s, _tx| {
                if s.features.profile.id == id {
                    unfriend(s);
                }
            },
        )
        .danger(),
    );
}

fn unfriend(s: &mut State) {
    let (id, name) = (s.features.profile.id.clone(), head::name(s));
    let shown = name.clone();
    change(
        s,
        "app__social_unfriend",
        String::new(),
        move |host| async move {
            let query = input(json!({ "targetUserId": id, "targetDisplayName": name }))?;
            to_json(host.social().unfriend(query).await)
        },
        move |s, outcome: Value, _tx| {
            super::model::merge(
                &mut s.features.profile.user,
                &json!({ "isFriend": false, "friendRequestStatus": "" }),
            );
            if local_failed(&outcome) {
                s.ui.toasts.info(i18n::display(
                    "dialog.user.toast.applied_on_vrchat_but_local_update_failed",
                ));
            } else {
                s.ui.toasts.success(i18n::display_with(
                    "dialog.user.dynamic.unfriended_value",
                    &[("value", &shown)],
                ));
            }
        },
    );
}

/// Invites them to where you are, after asking.
pub(super) fn ask_invite(s: &mut State) {
    let id = s.features.profile.id.clone();
    s.ui.confirm = Some(Confirm::new(
        i18n::display("dialog.user.modal.send_invite"),
        head::name(s),
        i18n::display("dialog.user.actions.invite"),
        move |s, tx| {
            crate::features::invites::invite_to_instance(s, "", vec![id.clone()], tx);
        },
    ));
}

pub(super) fn ask_request_invite(s: &mut State) {
    let (id, name) = (s.features.profile.id.clone(), head::name(s));
    s.ui.confirm = Some(Confirm::new(
        i18n::display("dialog.user.modal.request_invite"),
        name.clone(),
        i18n::display("dialog.user.actions.request_invite"),
        move |s, tx| crate::features::invites::request_invite(s, &id, &name, false, tx),
    ));
}

/// Opens whoever made the avatar they are wearing.
pub(super) fn show_avatar_author(s: &mut State) {
    let avatar = field(&s.features.profile.user, "currentAvatar").to_owned();
    load(
        s,
        "app__avatar_get",
        move |host| async move {
            let query = input(json!({ "avatarId": avatar }))?;
            let out = to_json(host.local_data().avatar_get(query).await)?;
            Ok(field(&out, "authorId").to_owned())
        },
        |s, result: Result<String, String>, tx| match result {
            Ok(owner) if !owner.is_empty() => {
                crate::shell::inspect(s, crate::entitydialog::Kind::User, &owner, "", tx);
            }
            Ok(_) => s.ui.toasts.error(i18n::display("dialog.user.error.avatar_author_unavailable")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
