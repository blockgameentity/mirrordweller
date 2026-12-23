//! The assistant's default model and behaviour, and whether language model
//! endpoints go through the custom proxy.

use rune::{El, Tx, text};
use rune_kit::Kit;
use serde_json::Value;
use vrcx_0_assistant::LlmEndpointDto;

use super::mcp;
use crate::features::settings::rows;
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;

const MODES: [&str; 3] = ["auto", "guided", "open"];

#[derive(Debug, Clone, Default)]
pub struct Data {
    endpoints: Option<Vec<LlmEndpointDto>>,
    endpoint: Option<String>,
    model: Option<String>,
    mode: String,
    proxy: Option<bool>,
    proxy_busy: bool,
}

fn data(s: &mut State) -> &mut Data {
    &mut s.features.settings.custom.ai
}

/// The default model and playbook mode, as the host keeps them.
fn apply(s: &mut State, selection: &Value) {
    let data = data(s);
    data.endpoint = selection["endpointId"].as_str().map(str::to_owned);
    data.model = selection["model"].as_str().map(str::to_owned);
    data.mode = selection["playbookMode"].as_str().unwrap_or("auto").to_owned();
}

pub fn load(s: &mut State, _tx: &mut Tx) {
    mcp::load(s);
    s.backend.call(
        "app__assistant_runtime_status",
        |host| async move {
            let assistant = host.assistant().await?;
            let endpoints = assistant.endpoint_list().map_err(|error| error.to_string())?;
            let status = assistant.runtime_status().map_err(|error| error.to_string())?;
            let selection = serde_json::to_value(status.last_selection)
                .map_err(|error| error.to_string())?;
            let proxy = assistant.follow_custom_proxy().map_err(|error| error.to_string())?;
            Ok::<_, String>((endpoints, selection, proxy))
        },
        |s, result, _tx| match result {
            Ok((endpoints, selection, proxy)) => {
                apply(s, &selection);
                let data = data(s);
                data.endpoints = Some(endpoints);
                data.proxy = Some(proxy);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Changes the default model or the playbook mode, keeping the other as the
/// host has it now.
fn choose(s: &mut State, patch: Value) {
    s.backend.call(
        "app__assistant_set_default_runtime",
        move |host| async move {
            let assistant = host.assistant().await?;
            let status = assistant.runtime_status().map_err(|error| error.to_string())?;
            let mut next = serde_json::to_value(status.last_selection)
                .map_err(|error| error.to_string())?;
            if let (Some(next), Value::Object(patch)) = (next.as_object_mut(), patch) {
                next.extend(patch);
            }
            let mode = serde_json::from_value(next["playbookMode"].clone())
                .map_err(|error| error.to_string())?;
            let saved = assistant
                .set_default_runtime(
                    next["endpointId"].as_str().map(str::to_owned),
                    next["model"].as_str().map(str::to_owned),
                    mode,
                )
                .map_err(|error| error.to_string())?;
            serde_json::to_value(saved).map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(selection) => apply(s, &selection),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn set_proxy(s: &mut State, on: bool) {
    let data = data(s);
    if data.proxy_busy {
        return;
    }
    data.proxy_busy = true;
    s.backend.call(
        "app__llm_endpoint_set_follow_custom_proxy",
        move |host| async move {
            host.assistant()
                .await?
                .set_follow_custom_proxy(on)
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            self::data(s).proxy_busy = false;
            match result {
                Ok(on) => self::data(s).proxy = Some(on),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

fn manage(k: &Kit, key: &str, words: &str) -> El {
    rows::button(k, key, &i18n::display(words), |s, _tx| {
        s.ui.open = Some("tool:llm-endpoints".into());
    })
}

/// Whether there is any model to pick: `None` while the endpoints load.
fn has_models(data: &Data) -> Option<bool> {
    let endpoints = data.endpoints.as_ref()?;
    Some(endpoints.iter().any(|endpoint| !endpoint.models.is_empty()))
}

fn model_picker(s: &State, k: &Kit, layer: &mut Vec<El>, label: &str) -> El {
    let data = &s.features.settings.custom.ai;
    let mut items = vec![(String::new(), i18n::display("view.settings.ai.default_model_unset"))];
    for endpoint in data.endpoints.iter().flatten() {
        for model in &endpoint.models {
            items.push((
                format!("{}\n{model}", endpoint.id),
                format!("{model} · {}", endpoint.name),
            ));
        }
    }
    let current = data
        .endpoint
        .as_ref()
        .zip(data.model.as_ref())
        .map(|(endpoint, model)| format!("{endpoint}\n{model}"))
        .unwrap_or_default();
    rows::select(k, s, layer, "assistant-model", label, items, &current, |s, value, _tx| {
        let Some((endpoint, model)) = value.split_once('\n') else { return };
        choose(s, serde_json::json!({ "endpointId": endpoint, "model": model }));
    })
}

#[must_use]
pub fn row(s: &State, k: &Kit, layer: &mut Vec<El>, entry: &Entry) -> Option<El> {
    if entry.id.starts_with("ai.mcp") {
        return mcp::row(s, k, entry);
    }
    let data = &s.features.settings.custom.ai;
    let label = i18n::display(entry.label_key);
    let detail = entry.description_key.map(i18n::display);
    let control = match entry.id {
        "ai.assistant.default-model" => match has_models(data) {
            None => rune_kit::Spinner::new().build(k),
            Some(false) => rows::controls([
                text(i18n::display("view.settings.ai.setup_hint"))
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .max_w(280.0)
                    .wrap(),
                manage(k, "assistant-add", "view.tools.llm_endpoints.add"),
            ]),
            Some(true) => model_picker(s, k, layer, &label),
        },
        "ai.assistant.playbook-mode" => {
            // Nothing to steer until there is a model.
            if has_models(data) != Some(true) {
                return Some(rune::el().key(entry.id.to_owned()));
            }
            let items = MODES
                .iter()
                .map(|mode| {
                    let words = format!("assistant.settings.playbook_mode_{mode}");
                    ((*mode).to_owned(), i18n::display(&words))
                })
                .collect();
            rows::select(k, s, layer, "playbook-mode", &label, items, &data.mode, |s, mode, _tx| {
                choose(s, serde_json::json!({ "playbookMode": mode }));
            })
        }
        "ai.endpoints.follow-custom-proxy" => {
            let on = data.proxy.unwrap_or(true);
            rows::switch(k, "switch:llm-proxy", &label, on, |s, on, _tx| {
                set_proxy(s, on);
            })
        }
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

/// The way to the endpoints themselves, below their settings.
#[must_use]
pub fn endpoints_extra(k: &Kit) -> Vec<El> {
    let button = manage(k, "llm-manage", "assistant.runtime.manage_endpoints");
    vec![rune::row().w_full().px(12.0).py(6.0).child(button)]
}
