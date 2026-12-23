//! The self-hosted recorder: connecting it, leaving it and keeping up with it.

use std::sync::Arc;
use std::time::Duration;

use rune::TextEdit;
use serde::de::DeserializeOwned;
use serde_json::Value;
use vrcx_0_runtime_host_desktop::feed_logger::FeedLoggerError;

use super::frame::{with, words};
use super::record_model::{self as model, History, Probe, Settings, SyncEvent};
use crate::backend::Host;
use crate::state::State;
use crate::store::Load;

const POLL: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Default)]
pub(super) struct Record {
    pub load: Load,
    pub settings: Settings,
    pub backup_ready: bool,
    pub probe: Probe,
    pub history: History,
    pub busy: bool,
    /// Frames of a sync that is running.
    pub syncing: Option<u32>,
    pub connect_error: String,
    pub address: TextEdit,
    pub password: TextEdit,
    pub entering_password: bool,
    /// Kept between openings, as the warning need only be accepted once a run.
    pub acknowledged: bool,
    pub save_password: bool,
    pub qr: bool,
    pub username: TextEdit,
    pub vrc_password: TextEdit,
    pub relogin: bool,
    pub method: String,
    pub code: TextEdit,
    pub editing_webhook: bool,
    pub webhook_url: TextEdit,
    pub webhook_format: String,
    pub events_open: bool,
    pub ticking: bool,
    pub polling: bool,
    pub generation: u64,
}

pub(super) fn explain(error: &FeedLoggerError) -> String {
    let code = serde_json::to_value(error.code()).unwrap_or_default();
    with(model::error_key(code.as_str().unwrap_or_default()), &[("message", &error.to_string())])
}

pub(super) fn decode<T: DeserializeOwned>(value: impl serde::Serialize) -> Result<T, String> {
    serde_json::to_value(value)
        .and_then(serde_json::from_value)
        .map_err(|error| error.to_string())
}

pub(super) fn load(s: &mut State) {
    let old = std::mem::take(&mut s.features.tooldialogs.record);
    s.features.tooldialogs.record = Record {
        load: Load::Loading,
        acknowledged: old.acknowledged,
        save_password: true,
        webhook_format: "discord".into(),
        generation: old.generation + 1,
        ..Record::default()
    };
    refresh(s);
}

fn current(s: &State, generation: u64) -> bool {
    s.features.tooldialogs.record.generation == generation
}

/// Reads what is stored, then asks the recorder how it is.
pub(super) fn refresh(s: &mut State) {
    let generation = s.features.tooldialogs.record.generation;
    s.backend.blocking(
        "app__feed_logger_settings_get",
        |host| {
            let runtime = host.feed_logger();
            let settings: Settings =
                decode(runtime.settings_view().map_err(|error| explain(&error))?)?;
            let backup: Value = decode(host.profile_backup().settings())?;
            let ready = backup["autoEnabled"].as_bool().unwrap_or_default()
                && !backup["autoTargetDir"].as_str().unwrap_or_default().is_empty();
            let history: History =
                runtime.backfill_history().ok().and_then(|it| decode(it).ok()).unwrap_or_default();
            Ok::<_, String>((settings, ready, history))
        },
        move |s, result, _tx| {
            if !current(s, generation) {
                return;
            }
            let data = &mut s.features.tooldialogs.record;
            match result {
                Ok((settings, ready, history)) => {
                    let connected = settings.address.is_some();
                    data.settings = settings;
                    data.backup_ready = ready;
                    data.history = history;
                    data.load = Load::Ready;
                    if connected {
                        probe(s);
                    } else {
                        data.probe = Probe::default();
                    }
                }
                Err(error) => data.load = Load::Failed(error),
            }
        },
    );
}

async fn ask_status(host: Arc<Host>) -> Result<Probe, String> {
    let found = host.feed_logger().probe().await.map_err(|error| explain(&error))?;
    decode(found)
}

fn probe(s: &mut State) {
    let generation = s.features.tooldialogs.record.generation;
    s.backend.call("app__feed_logger_status", ask_status, move |s, result, _tx| {
        if !current(s, generation) {
            return;
        }
        match result {
            Ok(found) => take(s, found),
            Err(error) => s.ui.toasts.error(error),
        }
    });
}

fn take(s: &mut State, probe: Probe) {
    let data = &mut s.features.tooldialogs.record;
    if let Some(status) = probe.connected() {
        if !status.session.methods.contains(&data.method) {
            data.method = status.session.methods.first().cloned().unwrap_or_else(|| "totp".into());
        }
    }
    let waiting = probe
        .connected()
        .and_then(|status| status.device_login.as_ref())
        .is_some_and(|login| login.state == "waiting");
    data.probe = probe;
    if waiting {
        data.qr = true;
        poll(s);
        tick(s);
    }
}

/// Watches for the phone's answer while a code is on screen.
fn poll(s: &mut State) {
    let data = &mut s.features.tooldialogs.record;
    if data.polling {
        return;
    }
    data.polling = true;
    let generation = data.generation;
    s.backend.call(
        "app__feed_logger_status",
        |host| async move {
            tokio::time::sleep(POLL).await;
            ask_status(host).await
        },
        move |s, result, _tx| {
            if !current(s, generation) {
                return;
            }
            s.features.tooldialogs.record.polling = false;
            if s.features.tooldialogs.loaded == Some("offline-record") {
                if let Ok(found) = result {
                    take(s, found);
                }
            }
        },
    );
}

fn waiting(s: &State) -> bool {
    s.features.tooldialogs.loaded == Some("offline-record")
        && s
            .features
            .tooldialogs
            .record
            .probe
            .connected()
            .and_then(|status| status.device_login.as_ref())
            .is_some_and(|login| login.state == "waiting")
}

/// Redraws the countdown once a second while the code is on screen.
fn tick(s: &mut State) {
    let data = &mut s.features.tooldialogs.record;
    if data.ticking {
        return;
    }
    data.ticking = true;
    let generation = data.generation;
    s.backend.call(
        "record_login_tick",
        |_host| async {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            Ok::<_, String>(())
        },
        move |s, _result, _tx| {
            if !current(s, generation) {
                return;
            }
            s.features.tooldialogs.record.ticking = false;
            if waiting(s) {
                tick(s);
            }
        },
    );
}

pub(super) fn on_health(s: &mut State, payload: &Value) {
    if s.features.tooldialogs.loaded != Some("offline-record") {
        return;
    }
    match serde_json::from_value::<Probe>(payload.clone()) {
        Ok(found) => take(s, found),
        Err(error) => s.ui.toasts.error(error.to_string()),
    }
}

/// Said wherever the user is: history has been filled in, or could not be.
pub(super) fn on_sync(s: &mut State, payload: &Value) {
    let Ok(event) = serde_json::from_value::<SyncEvent>(payload.clone()) else {
        return;
    };
    let data = &mut s.features.tooldialogs.record;
    match event.state.as_str() {
        "pulling" | "writing" => {
            data.syncing = Some(event.frames);
            return;
        }
        "finished" => {
            data.syncing = None;
            if event.inserted > 0 {
                s.ui.toasts.success(with(
                    "offline_record.toast.backfilled",
                    &[("count", &event.inserted.to_string())],
                ));
            }
            if event.skipped > 0 {
                s.ui.toasts.warning(with(
                    "offline_record.toast.skipped",
                    &[("count", &event.skipped.to_string())],
                ));
            }
        }
        "failed" => {
            data.syncing = None;
            s.ui.toasts.error(format!(
                "{}: {}",
                words("offline_record.toast.backfill_failed"),
                event.message
            ));
        }
        _ => return,
    }
    if s.features.tooldialogs.loaded == Some("offline-record") {
        refresh(s);
    }
}
