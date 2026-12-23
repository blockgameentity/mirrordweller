//! What can be done to an avatar, from the page, its menus and the panel.

use std::future::Future;
use std::sync::Arc;

use serde_json::Value;
use vrcx_0_contracts::vrchat_requests::{AvatarReleaseStatus, AvatarUpdateRequest};

use crate::backend::Host;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

/// VRChat's JSON, or the message it refused with.
pub fn answer(status: i32, data: &str) -> Result<Value, String> {
    let json: Value = serde_json::from_str(data).unwrap_or(Value::Null);
    if (200..300).contains(&status) {
        return Ok(json);
    }
    let message = json
        .pointer("/error/message")
        .or_else(|| json.get("error"))
        .and_then(Value::as_str)
        .map(|text| text.trim_matches('"').to_owned());
    Err(message.unwrap_or_else(|| format!("VRChat answered with status {status}")))
}

/// Runs a change to one avatar: one at a time, and only for the account that
/// asked for it.
pub fn change<T, Fut>(
    s: &mut State,
    id: &str,
    name: &'static str,
    failed: &'static str,
    work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
    done: impl FnOnce(&mut State, T) + Send + 'static,
) where
    T: Send + 'static,
    Fut: Future<Output = Result<T, String>> + Send + 'static,
{
    if id.is_empty() || !s.features.avatars.busy.insert(id.to_owned()) {
        return;
    }
    let (id, owner) = (id.to_owned(), s.store.me().to_owned());
    s.backend.call(name, work, move |s, result: Result<T, String>, _| {
        s.features.avatars.busy.remove(&id);
        if s.store.me() != owner {
            return;
        }
        match result {
            Ok(value) => done(s, value),
            Err(error) => {
                s.ui.toasts.error(format!("{}: {error}", i18n::display(failed)));
            }
        }
    });
}

fn select(s: &mut State, id: &str, fallback: bool) {
    let avatar = id.to_owned();
    let (name, failed) = if fallback {
        ("app__vrchat_avatar_select_fallback", "dialog.avatar.toast.failed_to_select_fallback_avatar")
    } else {
        ("app__vrchat_avatar_select", "view.my_avatars.toast.failed_to_select_avatar")
    };
    change(
        s,
        id,
        name,
        failed,
        move |host| async move {
            let runtime = host.avatars();
            let outcome = if fallback {
                runtime.select_fallback(avatar).await
            } else {
                runtime.select(avatar).await
            }
            .map_err(|error| error.to_string())?;
            let user = answer(outcome.response.status, &outcome.response.data)?;
            if user.get("id").and_then(Value::as_str).unwrap_or_default().is_empty() {
                return Err("VRChat returned no current user".to_owned());
            }
            if outcome.applied {
                if let Err(error) = host.refresh_current_user().await {
                    tracing::warn!(%error, "could not refresh the current user");
                }
            }
            Ok(outcome.applied)
        },
        move |s, applied: bool| {
            if applied {
                s.ui.toasts.success(i18n::display(if fallback {
                    "dialog.avatar.empty.fallback_avatar_updated"
                } else {
                    "view.my_avatars.success.avatar_selected"
                }));
            }
        },
    );
}

/// Wears the avatar, unless it is already worn.
pub fn wear(s: &mut State, id: &str) {
    s.ui.open = None;
    if id != super::current_avatar(s) {
        select(s, id, false);
    }
}

/// Makes the avatar the one shown to people who cannot see the worn one.
pub fn wear_fallback(s: &mut State, id: &str, name: &str) {
    s.ui.open = None;
    let (id, name) = (id.to_owned(), name.to_owned());
    s.ui.confirm = Some(Confirm::new(
        i18n::display("dialog.avatar.modal.select_fallback_avatar"),
        i18n::display_with(
            "dialog.avatar.dynamic.use_value_as_your_vrchat_fallback_avatar",
            &[("value", &name)],
        ),
        i18n::display("dialog.avatar.modal.select_fallback"),
        move |s, _| select(s, &id, true),
    ));
}

/// Saves `params` and takes VRChat's answer into the list and the panel.
pub fn save(
    s: &mut State,
    params: AvatarUpdateRequest,
    done: &'static str,
    failed: &'static str,
) {
    let id = params.id.clone();
    let target = id.clone();
    // Used when VRChat accepts the change but does not send the avatar back.
    let sent = serde_json::to_value(&params).unwrap_or_default();
    change(
        s,
        &id,
        "app__vrchat_avatar_save",
        failed,
        move |host| async move {
            let response = host
                .avatars()
                .save(target, params)
                .await
                .map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, json: Value| {
            if json.get("id").is_some() {
                super::changed(s, &json);
            } else if let Some(row) = super::row(s, sent["id"].as_str().unwrap_or_default()) {
                let mut merged = serde_json::json!({
                    "id": row.id, "name": row.name, "description": row.description,
                    "releaseStatus": row.release_status, "authorId": row.author_id,
                    "authorName": row.author_name, "imageUrl": row.image_url,
                    "tags": row.vrc_tags,
                });
                if let (Some(merged), Some(sent)) = (merged.as_object_mut(), sent.as_object()) {
                    merged.extend(sent.clone());
                }
                super::changed(s, &merged);
            }
            s.ui.toasts.success(i18n::display(done));
        },
    );
}

/// Asks, then publishes the avatar or takes it back.
pub fn set_release(s: &mut State, id: &str, name: &str, public: bool) {
    s.ui.open = None;
    let id = id.to_owned();
    let status = if public { AvatarReleaseStatus::Public } else { AvatarReleaseStatus::Private };
    let (title, action, done) = if public {
        (
            "view.my_avatars.modal.make_avatar_public",
            "view.my_avatars.label.make_public",
            "view.my_avatars.label.avatar_made_public",
        )
    } else {
        (
            "view.my_avatars.modal.make_avatar_private",
            "view.my_avatars.label.make_private",
            "view.my_avatars.label.avatar_made_private",
        )
    };
    let confirm = Confirm::new(
        i18n::display(title),
        name.to_owned(),
        i18n::display(action),
        move |s, _| {
            let params = AvatarUpdateRequest {
                id: id.clone(),
                name: None,
                description: None,
                primary_style: None,
                secondary_style: None,
                tags: None,
                release_status: Some(status),
            };
            save(s, params, done, "dialog.avatar.toast.failed_to_update_avatar_release_status");
        },
    );
    s.ui.confirm = Some(if public { confirm } else { confirm.danger() });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Impostor {
    Create,
    Delete,
    Regenerate,
}

/// Asks, then queues or removes the avatar's impostor.
pub fn impostor(s: &mut State, id: &str, name: &str, what: Impostor) {
    s.ui.open = None;
    let id = id.to_owned();
    let (title, action, done, failed) = match what {
        Impostor::Create => (
            "dialog.avatar.modal.create_impostor_title",
            "dialog.avatar.modal.create",
            "dialog.avatar.toast.impostor_queued_for_creation",
            "dialog.avatar.toast.failed_to_create_impostor",
        ),
        Impostor::Delete => (
            "dialog.avatar.modal.delete_impostor_title",
            "common.actions.delete",
            "dialog.avatar.toast.impostor_deleted",
            "dialog.avatar.toast.failed_to_delete_impostor",
        ),
        Impostor::Regenerate => (
            "dialog.avatar.modal.regenerate_impostor_title",
            "dialog.avatar.modal.regenerate",
            "dialog.avatar.toast.impostor_queued_for_regeneration",
            "dialog.avatar.toast.failed_to_regenerate_impostor",
        ),
    };
    let confirm = Confirm::new(
        i18n::display(title),
        name.to_owned(),
        i18n::display(action),
        move |s, _| run_impostor(s, &id, what, done, failed),
    );
    s.ui.confirm = Some(if what == Impostor::Create { confirm } else { confirm.danger() });
}

fn run_impostor(s: &mut State, id: &str, what: Impostor, done: &'static str, failed: &'static str) {
    let avatar = id.to_owned();
    let name = match what {
        Impostor::Delete => "app__vrchat_avatar_impostor_delete",
        _ => "app__vrchat_avatar_impostor_create",
    };
    change(
        s,
        id,
        name,
        failed,
        move |host| async move {
            let runtime = host.avatars();
            if what != Impostor::Create {
                let response = runtime
                    .delete_impostor(avatar.clone())
                    .await
                    .map_err(|error| error.to_string())?;
                answer(response.status, &response.data)?;
            }
            if what != Impostor::Delete {
                let response = runtime
                    .create_impostor(avatar)
                    .await
                    .map_err(|error| error.to_string())?;
                answer(response.status, &response.data)?;
            }
            Ok(())
        },
        move |s, ()| {
            s.ui.toasts.success(i18n::display(done));
            crate::features::avatarview::refresh(s);
        },
    );
}

/// Asks, then deletes the avatar from VRChat.
pub fn delete(s: &mut State, id: &str, name: &str) {
    s.ui.open = None;
    let id = id.to_owned();
    let confirm = Confirm::new(
        i18n::display("dialog.avatar.modal.delete_avatar"),
        name.to_owned(),
        i18n::display("common.actions.delete"),
        move |s, _| run_delete(s, &id),
    );
    s.ui.confirm = Some(confirm.danger());
}

fn run_delete(s: &mut State, id: &str) {
    let (avatar, gone) = (id.to_owned(), id.to_owned());
    change(
        s,
        id,
        "app__vrchat_avatar_delete",
        "dialog.avatar.toast.failed_to_delete_avatar",
        move |host| async move {
            let response =
                host.avatars().delete(avatar).await.map_err(|error| error.to_string())?;
            answer(response.status, &response.data)?;
            Ok(host.refresh_current_user().await.is_ok())
        },
        move |s, refreshed: bool| {
            s.features.avatars.rows.retain(|row| row.id != gone);
            super::refilter(s);
            crate::features::avatarview::deleted(s, &gone);
            s.ui.toasts.success(i18n::display(if refreshed {
                "message.avatar.deleted"
            } else {
                "dialog.avatar.toast.avatar_deleted_but_current_user_snapshot_refresh"
            }));
        },
    );
}
