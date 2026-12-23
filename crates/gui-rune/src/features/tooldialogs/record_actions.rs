//! What the user can ask of the recorder.

use std::sync::Arc;

use rune::{TextEdit, Tx};
use serde_json::Value;
use vrcx_0_runtime_host_desktop::feed_logger::SettingsCheck;

use super::frame::words;
use super::record::{decode, explain, refresh};
use super::record_model::{self as model, Probe};
use crate::backend::Host;
use crate::state::State;
use crate::ui::Confirm;

/// Runs one step on the recorder, then looks again.
fn act<T, Fut>(
    s: &mut State,
    name: &'static str,
    work: impl FnOnce(Arc<Host>) -> Fut + Send + 'static,
    then: impl FnOnce(&mut State, T) + Send + 'static,
) where
    T: Send + 'static,
    Fut: std::future::Future<Output = Result<T, String>> + Send + 'static,
{
    s.features.tooldialogs.record.busy = true;
    s.backend.call(name, work, move |s, result, _tx| {
        s.features.tooldialogs.record.busy = false;
        match result {
            Ok(value) => {
                then(s, value);
                crate::features::tools::refresh_status(s);
            }
            Err(error) => s.ui.toasts.error(error),
        }
        if s.features.tooldialogs.loaded == Some("offline-record") {
            refresh(s);
        }
    });
}

pub(super) fn connect(s: &mut State, _tx: &mut Tx) {
    let data = &mut s.features.tooldialogs.record;
    let address = data.address.text.trim().to_owned();
    let password = data.password.text.clone();
    if data.busy || address.is_empty() || password.is_empty() {
        return;
    }
    data.connect_error.clear();
    act(
        s,
        "app__feed_logger_settings_save",
        move |host| async move {
            let runtime = host.feed_logger();
            match runtime.verify_settings(address, password).await {
                SettingsCheck::Verified(verified) => {
                    let probe =
                        runtime.adopt_settings(verified).map_err(|error| explain(&error))?;
                    decode::<Probe>(probe)
                }
                SettingsCheck::Unhealthy(probe) => decode(probe),
                SettingsCheck::Invalid(error) => Err(explain(&error)),
            }
        },
        |s, probe| {
            if probe.state != "connected" {
                let me = s.store.me().to_owned();
                s.features.tooldialogs.record.connect_error = words(
                    model::health(&probe, &me)
                        .map_or("offline_record.action_failed", |(_, key)| key),
                );
            }
        },
    );
}

pub(super) fn push_credentials(s: &mut State, _tx: &mut Tx) {
    let data = &s.features.tooldialogs.record;
    let username = data.username.text.trim().to_owned();
    let password = data.vrc_password.text.clone();
    let save = data.save_password;
    if data.busy || !data.acknowledged || username.is_empty() || password.is_empty() {
        return;
    }
    act(
        s,
        "app__feed_logger_push_credentials",
        move |host| async move {
            let pushed = host.feed_logger().push_credentials(username, password, save).await;
            pushed.map(drop).map_err(|error| explain(&error))
        },
        |s, ()| s.features.tooldialogs.record.vrc_password = TextEdit::default(),
    );
}

pub(super) fn push_saved(s: &mut State, _tx: &mut Tx) {
    let save = s.features.tooldialogs.record.save_password;
    act(
        s,
        "app__feed_logger_push_saved_credentials",
        move |host| async move {
            let pushed = host.feed_logger().push_saved_credentials(save).await;
            pushed.map(drop).map_err(|error| explain(&error))
        },
        |_, ()| {},
    );
}

pub(super) fn submit_code(s: &mut State, _tx: &mut Tx) {
    let data = &s.features.tooldialogs.record;
    let (method, code) = (data.method.clone(), data.code.text.trim().to_owned());
    if data.busy || !data.acknowledged || code.is_empty() {
        return;
    }
    act(
        s,
        "app__feed_logger_submit_two_factor",
        move |host| async move {
            let sent = host.feed_logger().submit_two_factor(method, code).await;
            sent.map(drop).map_err(|error| explain(&error))
        },
        |s, ()| s.features.tooldialogs.record.code = TextEdit::default(),
    );
}

pub(super) fn start_qr(s: &mut State, _tx: &mut Tx) {
    act(
        s,
        "app__feed_logger_start_device_login",
        |host| async move {
            let started = host.feed_logger().start_device_login().await;
            started.map(drop).map_err(|error| explain(&error))
        },
        |_, ()| {},
    );
}

pub(super) fn cancel_qr(s: &mut State, _tx: &mut Tx) {
    act(
        s,
        "app__feed_logger_cancel_device_login",
        |host| async move {
            host.feed_logger().cancel_device_login().await.map_err(|error| explain(&error))
        },
        |_, ()| {},
    );
}

pub(super) fn save_webhook(s: &mut State, remove: bool) {
    let data = &s.features.tooldialogs.record;
    let url = (!remove).then(|| data.webhook_url.text.trim().to_owned());
    if data.busy || url.as_deref() == Some("") {
        return;
    }
    let format = data.webhook_format.clone();
    act(
        s,
        "app__feed_logger_set_webhook",
        move |host| async move {
            let format = serde_json::from_value(Value::String(format))
                .map_err(|error| error.to_string())?;
            host.feed_logger().set_webhook(url, format).await.map_err(|error| explain(&error))
        },
        |s, ()| {
            let data = &mut s.features.tooldialogs.record;
            data.webhook_url = TextEdit::default();
            data.editing_webhook = false;
        },
    );
}

pub(super) fn test_webhook(s: &mut State, _tx: &mut Tx) {
    act(
        s,
        "app__feed_logger_test_webhook",
        |host| async move {
            host.feed_logger().test_webhook().await.map_err(|error| explain(&error))
        },
        |s, ()| s.ui.toasts.success(words("offline_record.webhook_test_sent")),
    );
}

pub(super) fn sync_now(s: &mut State, _tx: &mut Tx) {
    act(
        s,
        "app__feed_logger_sync",
        |host| async move {
            let report = host.feed_logger().sync_now().await.map_err(|error| explain(&error))?;
            decode::<Value>(report)
        },
        |s, report| {
            if report["result"] == "accountMismatch" {
                s.ui.toasts.error(words("offline_record.health.account_mismatch"));
            }
        },
    );
}

/// Pulls what only the recorder has before it is let go of, then runs `next`.
/// A failure asks first, because those records would be lost.
fn sync_before(s: &mut State, next: fn(&mut State)) {
    let synced = s
        .features
        .tooldialogs
        .record
        .probe
        .connected()
        .is_some_and(|status| status.unsynced_frames == 0);
    if synced {
        next(s);
        return;
    }
    s.features.tooldialogs.record.busy = true;
    s.backend.call(
        "app__feed_logger_sync",
        |host| async move {
            host.feed_logger().sync_now().await.map(drop).map_err(|error| explain(&error))
        },
        move |s, result, _tx| {
            s.features.tooldialogs.record.busy = false;
            match result {
                Ok(()) => next(s),
                Err(error) => ask_continue(s, "sync", &error, next),
            }
        },
    );
}

fn ask_continue(s: &mut State, failure: &str, error: &str, next: fn(&mut State)) {
    let detail = words(&format!("offline_record.{failure}_failed_description"));
    s.ui.confirm = Some(
        Confirm::new(
            words(&format!("offline_record.{failure}_failed_title")),
            format!("{detail}\n{error}"),
            words("offline_record.continue_anyway"),
            move |s: &mut State, _tx| next(s),
        )
        .danger(),
    );
}

fn unpair(s: &mut State, next: fn(&mut State)) {
    s.features.tooldialogs.record.busy = true;
    s.backend.call(
        "app__feed_logger_unpair",
        |host| async move { host.feed_logger().unpair().await.map_err(|error| explain(&error)) },
        move |s, result, _tx| {
            s.features.tooldialogs.record.busy = false;
            match result {
                Ok(()) => next(s),
                Err(error) => ask_continue(s, "sign_out", &error, next),
            }
        },
    );
}

fn forget(s: &mut State) {
    s.features.tooldialogs.record.busy = true;
    s.backend.blocking(
        "app__feed_logger_settings_clear",
        |host| host.feed_logger().clear_settings().map_err(|error| explain(&error)),
        |s, result, _tx| {
            s.features.tooldialogs.record.busy = false;
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
            let data = &mut s.features.tooldialogs.record;
            data.address = TextEdit::default();
            data.password = TextEdit::default();
            data.entering_password = false;
            crate::features::tools::refresh_status(s);
            refresh(s);
        },
    );
}

pub(super) fn ask_disconnect(s: &mut State, _tx: &mut Tx) {
    confirm_disconnect(s);
}

pub(super) fn confirm_disconnect(s: &mut State) {
    s.ui.confirm = Some(
        Confirm::new(
            words("offline_record.disconnect_confirm_title"),
            words("offline_record.disconnect_confirm_description"),
            words("offline_record.disconnect"),
            |s: &mut State, _tx| sync_before(s, |s| unpair(s, forget)),
        )
        .danger(),
    );
}

pub(super) fn ask_sign_out(s: &mut State, _tx: &mut Tx) {
    s.ui.confirm = Some(
        Confirm::new(
            words("offline_record.sign_out_confirm_title"),
            words("offline_record.sign_out_confirm_description"),
            words("offline_record.sign_out"),
            |s: &mut State, _tx| {
                sync_before(s, |s| {
                    act(
                        s,
                        "app__feed_logger_unpair",
                        |host| async move {
                            let gone = host.feed_logger().unpair().await;
                            gone.map_err(|error| explain(&error))
                        },
                        |_, ()| {},
                    );
                });
            },
        )
        .danger(),
    );
}
