//! The local integration API that other programs connect to.

use std::fmt::Display;
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::{El, TextEdit, Tx, text};
use rune_kit::{Checkbox, Kit, TextInput};
use serde::Serialize;
use serde_json::Value;

use super::{Open, dialog};
use crate::backend::Host;
use crate::backend::events::Event;
use crate::features::settings::rows;
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;

const PREFIX: &str = "view.settings.integrations.integration_api";

#[derive(Debug, Clone, Default)]
pub struct Data {
    status: Option<Value>,
    port: TextEdit,
    busy: bool,
    error: Option<String>,
    /// The start failure last announced, so a repeat does not toast again.
    announced: Option<(String, Instant)>,
}

/// A port a server may listen on.
pub(super) fn typed_port(text: &str) -> Option<u16> {
    text.trim().parse::<u16>().ok().filter(|port| *port >= 1024)
}

fn data(s: &mut State) -> &mut Data {
    &mut s.features.settings.custom.api
}

fn words(key: &str) -> String {
    i18n::display(&format!("{PREFIX}.{key}"))
}

fn words_with(key: &str, values: &[(&str, &str)]) -> String {
    i18n::display_with(&format!("{PREFIX}.{key}"), values)
}

/// The words for a failure to listen on `port`, told apart by `code`.
fn failure_words(code: &str, port: Option<u64>) -> Option<String> {
    let key = match code {
        "portInUse" => "port_in_use",
        "bind" => "bind_failed",
        _ => return None,
    };
    Some(words_with(key, &[("port", &port?.to_string())]))
}

/// The same from an error's own message.
fn message(error: &str, port: u64) -> String {
    let code = if error.contains("already in use") {
        "portInUse"
    } else if error.contains("failed to bind") {
        "bind"
    } else {
        ""
    };
    failure_words(code, Some(port)).unwrap_or_else(|| error.to_owned())
}

fn apply(s: &mut State, status: Value) {
    let data = self::data(s);
    data.port = TextEdit::new(status["port"].as_u64().unwrap_or(8799).to_string());
    let failure = &status["lastError"];
    data.error = failure["message"].as_str().map(|text| {
        failure_words(failure["code"].as_str().unwrap_or_default(), failure["port"].as_u64())
            .unwrap_or_else(|| text.to_owned())
    });
    data.status = Some(status);
}

/// Runs a change and shows the status it answers with. After a failure the
/// status is read again, so the switches show what is really on. `port` is the
/// one a failure to listen is about.
fn run<F, Fut, T, E>(
    s: &mut State,
    command: &'static str,
    done: Option<&'static str>,
    port: u64,
    action: F,
) where
    F: FnOnce(Arc<Host>) -> Fut + Send + 'static,
    Fut: Future<Output = Result<T, E>> + Send + 'static,
    T: Serialize + Send,
    E: Display + Send + 'static,
{
    self::data(s).busy = true;
    s.backend.call(
        command,
        move |host| async move {
            let kept = host.clone();
            match action(host).await {
                Ok(status) => {
                    let status = serde_json::to_value(status).map_err(|error| error.to_string())?;
                    Ok::<_, String>((Some(status), None))
                }
                Err(error) => {
                    let current = kept.integration_api().status().await.ok();
                    let current = current.and_then(|status| serde_json::to_value(status).ok());
                    Ok((current, Some(message(&error.to_string(), port))))
                }
            }
        },
        move |s, result, _tx| {
            self::data(s).busy = false;
            let (status, error) = match result {
                Ok(answer) => answer,
                Err(error) => (None, Some(error)),
            };
            if let Some(status) = status {
                apply(s, status);
            }
            if let Some(error) = error {
                self::data(s).error = Some(error.clone());
                s.ui.toasts.error(error);
            } else if let Some(done) = done {
                s.ui.toasts.success(words(done));
            }
        },
    );
}

fn port_of(s: &State) -> u64 {
    let status = s.features.settings.custom.api.status.as_ref();
    status.and_then(|status| status["port"].as_u64()).unwrap_or(8799)
}

fn is_on(status: Option<&Value>, name: &str) -> bool {
    status.and_then(|status| status[name].as_bool()).unwrap_or(false)
}

pub fn load(s: &mut State) {
    let port = port_of(s);
    run(s, "app__integration_api_status", None, port, |host| async move {
        host.integration_api().status().await
    });
}

/// Whether the same failure was announced less than five seconds ago.
fn repeated(last: Option<&(String, Instant)>, key: &str, now: Instant) -> bool {
    last.is_some_and(|(seen, at)| seen == key && now.duration_since(*at) < Duration::from_secs(5))
}

/// Toasts that the server could not start, once per reason and port.
fn announce(s: &mut State, in_use: bool, port: u64) {
    let code = if in_use { "port_in_use" } else { "bind_failed" };
    let key = format!("{code}:{port}");
    let now = Instant::now();
    if repeated(self::data(s).announced.as_ref(), &key, now) {
        return;
    }
    self::data(s).announced = Some((key, now));
    let reason = words_with(code, &[("port", &port.to_string())]);
    s.ui.toasts.error(words_with("start_failed", &[("reason", &reason)]));
}

/// The server may have failed before this window was there to hear of it.
pub fn check_startup(s: &mut State) {
    s.backend.call(
        "app__integration_api_status",
        |host| async move {
            let status = host.integration_api().status().await;
            let status = status.map_err(|error| error.to_string())?;
            serde_json::to_value(status).map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            let Ok(status) = result else { return };
            let failure = &status["lastError"];
            if status["state"] == "error" && !failure.is_null() {
                let port = failure["port"].as_u64().or_else(|| status["port"].as_u64());
                announce(s, failure["code"] == "portInUse", port.unwrap_or_default());
            } else {
                self::data(s).announced = None;
            }
            apply(s, status);
        },
    );
}

/// Says why the server could not start, and reads the status again.
pub fn on_event(s: &mut State, event: &Event) {
    if event.name != "integrationApiStartFailed" {
        return;
    }
    let port = event.payload["port"].as_u64().unwrap_or_default();
    announce(s, event.payload["reason"] == "portInUse", port);
    if self::data(s).status.is_some() {
        load(s);
    }
}

fn apply_port(s: &mut State, _tx: &mut Tx) {
    let Some(port) = typed_port(&self::data(s).port.text) else {
        s.ui.toasts.error(words("port_invalid"));
        return;
    };
    run(s, "app__integration_api_set_port", None, u64::from(port), move |host| async move {
        host.integration_api().set_port(port).await
    });
}

fn state_words(status: Option<&Value>) -> String {
    let name = status.and_then(|status| status["state"].as_str()).unwrap_or("loading");
    words(&format!("status.{name}"))
}

#[must_use]
pub fn row(s: &State, k: &Kit, entry: &Entry) -> Option<El> {
    let data = &s.features.settings.custom.api;
    let status = data.status.as_ref();
    let label = i18n::display(entry.label_key);
    let mut detail = entry.description_key.map(i18n::display);
    let control = match entry.id {
        "integrations.api.enabled" => {
            let on = is_on(status, "enabled");
            rows::switch(k, "switch:api", &label, on, |s, enabled, _tx| {
                if self::data(s).busy {
                    return;
                }
                let port = port_of(s);
                run(s, "app__integration_api_set_enabled", None, port, move |host| async move {
                    host.integration_api().set_enabled(enabled).await
                });
            })
        }
        "integrations.api.information-types" => rows::button(
            k,
            "api-types",
            &i18n::display("common.actions.configure"),
            |s, _tx| s.features.settings.custom.open = Open::ApiTypes,
        ),
        "integrations.api.allow-lan" => {
            let on = is_on(status, "allowLanConnections");
            rows::switch(k, "switch:api-lan", &label, on, |s, enabled, _tx| {
                if self::data(s).busy {
                    return;
                }
                run(
                    s,
                    "app__integration_api_set_allow_lan_connections",
                    None,
                    port_of(s),
                    move |host| async move {
                        host.integration_api().set_allow_lan_connections(enabled).await
                    },
                );
            })
        }
        "integrations.api.port" => {
            if let Some(error) = &data.error {
                detail = Some(error.clone());
            }
            let field = TextInput::new(&data.port)
                .label(label.clone())
                .width(Some(90.0))
                .on_edit(|s: &mut State| &mut self::data(s).port)
                .on_submit(apply_port)
                .build(k)
                .key("api-port");
            let apply = rows::button(k, "api-port-apply", &words("port_apply"), apply_port);
            rows::controls([field, apply])
        }
        "integrations.api.status" => {
            let port = port_of(s).to_string();
            let count = status.and_then(|status| status["activeConnections"].as_u64()).unwrap_or(0).to_string();
            detail = Some(words_with(
                "port_active_connections",
                &[("port", &port), ("count", &count)],
            ));
            rows::controls([
                text(state_words(status)).font(k.ty.small).color(k.c.text_muted),
                rows::button(k, "api-refresh", &i18n::display("common.actions.refresh"), |s, _tx| {
                    load(s);
                }),
            ])
        }
        "integrations.api.token" => {
            let token = status.and_then(|status| status["token"].as_str()).unwrap_or_default().to_owned();
            let shown = text(token.clone()).font(k.ty.small).color(k.c.text_base).max_w(260.0);
            let copied = token.clone();
            let copy = rows::button(k, "api-copy", &i18n::display("common.actions.copy"), move |s, tx| {
                if !copied.is_empty() {
                    tx.copy(copied.clone());
                    s.ui.toasts.success(words("token_copied"));
                }
            });
            let rotate = rows::button(k, "api-rotate", &words("rotate_token"), |s, _tx| {
                if !self::data(s).busy {
                    run(
                        s,
                        "app__integration_api_rotate_token",
                        Some("token_rotated"),
                        port_of(s),
                        |host| async move { host.integration_api().rotate_token().await },
                    );
                }
            });
            rows::controls([shown.wrap(), copy, rotate])
        }
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

/// What programs can read. There is one kind so far and it cannot be turned off.
pub fn types(k: &Kit, layer: &mut Vec<El>) {
    let room = words("room_information");
    let fixed = rune::row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(Checkbox::new(true).label(room.clone()).hide_label().build(k).key("api-type-room"))
        .child(text(room).font(k.ty.ui).color(k.c.text_base).grow(1.0))
        .child(text(words("information_type_fixed")).font(k.ty.small).color(k.c.text_muted));
    let body = vec![
        rows::note(k, &words("information_types_description")),
        fixed,
        rows::note(k, &words("room_information_description")),
    ];
    dialog(k, layer, "settings-api-types", words("information_types"), 480.0, body);
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{repeated, typed_port};

    #[test]
    fn a_start_failure_is_announced_again_only_after_five_seconds() {
        let now = Instant::now();
        let last = ("bind_failed:8799".to_owned(), now);
        assert!(repeated(Some(&last), "bind_failed:8799", now + Duration::from_secs(4)));
        assert!(!repeated(Some(&last), "bind_failed:8799", now + Duration::from_secs(5)));
        assert!(!repeated(Some(&last), "bind_failed:80", now));
    }

    #[test]
    fn a_port_is_a_number_from_1024_up() {
        assert_eq!(typed_port(" 8799 "), Some(8799));
        assert_eq!(typed_port("80"), None);
        assert_eq!(typed_port("70000"), None);
        assert_eq!(typed_port("x"), None);
    }
}
