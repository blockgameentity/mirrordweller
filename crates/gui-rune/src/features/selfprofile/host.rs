//! Calling the runtime: the profile's reads and the changes to the account.

use std::fmt::Display;
use std::future::Future;
use std::sync::Arc;

use rune::Tx;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use vrcx_0_contracts::vrchat_api::VrchatResponse;

use super::model;
use crate::backend::Host;
use crate::i18n;
use crate::state::State;

pub(super) type Answer = Result<Value, String>;

pub(super) fn say(error: impl Display) -> String {
    error.to_string()
}

/// A command's input, built from the JSON the React client sends.
pub(super) fn input<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(say)
}

/// VRChat's answer, or what it said went wrong.
pub(super) fn body<E: Display>(response: Result<VrchatResponse, E>) -> Answer {
    let response = response.map_err(say)?;
    let json: Value = serde_json::from_str(&response.data).unwrap_or(Value::Null);
    if response.status >= 400 {
        let message = json
            .pointer("/error/message")
            .or_else(|| json.get("message"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        return Err(message.unwrap_or_else(|| format!("VRChat answered {}", response.status)));
    }
    Ok(json)
}

/// The signed-in user as the dialogs show them.
pub(super) fn me(s: &State) -> Value {
    let session = s.store.session.as_ref().map(|session| &session.user);
    model::with_appearance(session.unwrap_or(&Value::Null), &s.features.selfprofile.appearance)
}

/// Shows VRChat's updated user at once; the runtime's own event follows.
fn adopt(s: &mut State, user: &Value) {
    let Some(session) = s.store.session.as_mut() else { return };
    if model::text(user, "id") != session.user_id {
        return;
    }
    model::merge(&mut session.user, user);
    // The appearance answer is older than this one.
    if let Some(kept) = s.features.selfprofile.appearance.as_object_mut() {
        kept.retain(|key, _| user.get(key).is_none());
    }
}

/// A read for the open dialog; an answer for an earlier one is dropped.
pub(super) fn load<T, Fut>(
    s: &mut State,
    name: &'static str,
    work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
    land: impl FnOnce(&mut State, Result<T, String>, &mut Tx) + Send + 'static,
) where
    T: Send + 'static,
    Fut: Future<Output = Result<T, String>> + Send + 'static,
{
    let generation = s.features.selfprofile.generation;
    s.backend.call(name, work, move |s, result, tx| {
        if s.features.selfprofile.generation == generation {
            land(s, result, tx);
        }
    });
}

/// A change to the account: one at a time, a toast either way, and `after` only
/// when it worked and the same account is still signed in.
pub(super) fn change<T, Fut>(
    s: &mut State,
    name: &'static str,
    done: String,
    failed: &'static str,
    work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
    after: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
) where
    T: Send + 'static,
    Fut: Future<Output = Result<T, String>> + Send + 'static,
{
    if s.store.me().is_empty() {
        s.ui.toasts.error(i18n::display(
            "side_panel.error.cannot_update_profile_no_current_user_session_is_available",
        ));
        return;
    }
    if s.features.selfprofile.busy {
        return;
    }
    s.features.selfprofile.busy = true;
    let account = s.store.me().to_owned();
    s.backend.call(name, work, move |s, result, tx| {
        s.features.selfprofile.busy = false;
        if s.store.me() != account {
            return;
        }
        match result {
            Ok(value) => {
                if !done.is_empty() {
                    s.ui.toasts.success(done);
                }
                after(s, value, tx);
            }
            Err(error) => {
                s.ui.toasts.error(format!("{}: {error}", i18n::display(failed)));
            }
        }
    });
}

pub(super) async fn update_user(host: &Host, params: Value) -> Answer {
    let request = input(json!({ "params": params }))?;
    body(host.current_user_mutations().update_user(request).await)
}

pub(super) async fn update_profile(host: &Host, params: Value) -> Result<(), String> {
    let request = input(json!({ "params": params }))?;
    body(host.current_user_mutations().update_profile(request).await).map(drop)
}

pub(super) async fn tags(host: &Host, tags: Vec<String>, add: bool) -> Answer {
    let request = input(json!({ "tags": tags }))?;
    let mutations = host.current_user_mutations();
    body(if add {
        mutations.add_tags(request).await
    } else {
        mutations.remove_tags(request).await
    })
}

/// Asks the runtime to read the user again; a failure leaves what is shown.
pub(super) async fn refresh(host: &Host) {
    if let Err(error) = host.refresh_current_user().await {
        tracing::warn!(%error, "could not refresh the current user");
    }
}

/// Sends a change to the user object and shows VRChat's answer.
pub(super) fn patch(s: &mut State, params: Value, done: String, failed: &'static str) {
    patch_then(s, params, done, failed, |_, _| {});
}

pub(super) fn patch_then(
    s: &mut State,
    params: Value,
    done: String,
    failed: &'static str,
    after: impl FnOnce(&mut State, &mut Tx) + Send + 'static,
) {
    change(
        s,
        "app__vrchat_current_user_update",
        done,
        failed,
        move |host| async move {
            let user = update_user(&host, params).await?;
            refresh(&host).await;
            Ok(user)
        },
        move |s, user: Value, tx| {
            adopt(s, &user);
            after(s, tx);
        },
    );
}

/// The banner, decorations and the other fields only this endpoint has.
pub(super) fn fetch_appearance(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    if s.features.selfprofile.appearance.is_null() {
        s.features.selfprofile.load = crate::store::Load::Loading;
    }
    load(
        s,
        "app__vrchat_user_profile_get",
        move |host| async move { body(host.vrchat_remote().user_profile(me, true).await) },
        |s, result, _tx| match result {
            Ok(answer) => {
                s.features.selfprofile.appearance = answer;
                s.features.selfprofile.load = crate::store::Load::Ready;
                super::editor::arrived(s);
            }
            Err(error) => s.features.selfprofile.load = crate::store::Load::Failed(error),
        },
    );
}

/// An update to the profile endpoint: banner, icon or background.
pub(super) fn change_profile(s: &mut State, params: Value, done: String, failed: &'static str) {
    change(
        s,
        "app__vrchat_current_user_profile_update",
        done,
        failed,
        move |host| async move {
            update_profile(&host, params).await?;
            refresh(&host).await;
            Ok(())
        },
        |s, (), _tx| fetch_appearance(s),
    );
}
