//! The default language model, whether language models go through the custom
//! proxy, and the way to set them up.

use rune::{El, Tx, text};
use rune_kit::Kit;
use vrcx_0_llm::{LlmEndpointDto, ModelSelection};

use super::mcp;
use crate::features::settings::rows;
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Data {
    endpoints: Option<Vec<LlmEndpointDto>>,
    endpoint: Option<String>,
    model: Option<String>,
    proxy: Option<bool>,
    proxy_busy: bool,
}

fn data(s: &mut State) -> &mut Data {
    &mut s.features.settings.custom.ai
}

/// The default model, as the host keeps it.
fn apply(s: &mut State, selection: ModelSelection) {
    let data = data(s);
    data.endpoint = selection.endpoint_id;
    data.model = selection.model;
}

pub fn load(s: &mut State, _tx: &mut Tx) {
    mcp::load(s);
    s.backend.call(
        "app__llm_endpoint_list",
        |host| async move {
            let read = || {
                let llm = host.llm();
                Ok((llm.list()?, llm.default_model()?, llm.follow_custom_proxy()?))
            };
            read().map_err(|error: vrcx_0_llm::LlmEndpointError| error.to_string())
        },
        |s, result, _tx| match result {
            Ok((endpoints, selection, proxy)) => {
                apply(s, selection);
                let data = data(s);
                data.endpoints = Some(endpoints);
                data.proxy = Some(proxy);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn choose(s: &mut State, selection: ModelSelection) {
    s.backend.call(
        "app__llm_default_model_set",
        move |host| async move {
            host.llm()
                .set_default_model(&selection)
                .map(|()| selection)
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(selection) => apply(s, selection),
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
            host.llm()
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
    rows::select(k, s, layer, "default-model", label, items, &current, |s, value, _tx| {
        let (endpoint_id, model) = value
            .split_once('\n')
            .map(|(endpoint, model)| (endpoint.to_owned(), model.to_owned()))
            .unzip();
        choose(s, ModelSelection { endpoint_id, model });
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
        "ai.endpoints.default-model" => match has_models(data) {
            None => rune_kit::Spinner::new().build(k),
            Some(false) => rows::controls([
                text(i18n::display("view.settings.ai.setup_hint"))
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .w(250.0)
                    .wrap(),
                manage(k, "llm-add", "view.tools.llm_endpoints.add"),
            ]),
            Some(true) => model_picker(s, k, layer, &label),
        },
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
    let button = manage(k, "llm-manage", "view.settings.ai.manage_endpoints");
    vec![rune::row().w_full().px(12.0).py(6.0).child(button)]
}
