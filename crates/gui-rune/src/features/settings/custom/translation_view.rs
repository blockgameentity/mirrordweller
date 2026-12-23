//! What the translation dialog shows.

use rune::{El, row};
use rune_kit::{Kit, Spinner, TextArea, TextInput};

use super::translation::{Data, PROVIDERS, store, test};
use super::{Open, dialog};
use crate::features::settings::rows;
use crate::i18n;
use crate::state::State;

/// The model picker: following the assistant's model, or one of any endpoint.
fn model_items(data: &Data) -> Vec<(String, String)> {
    let follow = match &data.default {
        Some(Some((_, model))) => i18n::display_with(
            "dialog.translation_api.openai.model_follow_default",
            &[("model", model)],
        ),
        Some(None) => i18n::display("dialog.translation_api.openai.model_follow_default_unset"),
        None => i18n::display("dialog.translation_api.openai.model_follow_default_pending"),
    };
    let mut items = vec![(String::new(), follow)];
    for endpoint in &data.endpoints {
        for model in &endpoint.models {
            items.push((
                format!("{}\n{model}", endpoint.id),
                format!("{model} · {}", endpoint.name),
            ));
        }
    }
    // An assignment that is no longer offered still shows what it names.
    if let Some((endpoint, model)) = data.assigned() {
        let value = format!("{endpoint}\n{model}");
        if !items.iter().any(|(known, _)| *known == value) {
            items.push((value, model));
        }
    }
    items
}

/// Why the assigned model may not work, and whether that is certain.
fn assignment_note(data: &Data) -> Option<(String, bool)> {
    let (endpoint, model) = data.assigned()?;
    data.default.as_ref()?;
    match data.endpoints.iter().find(|known| known.id == endpoint) {
        None => Some((
            i18n::display("dialog.translation_api.openai.model_endpoint_removed"),
            true,
        )),
        Some(known) if !known.models.contains(&model) => Some((
            i18n::display_with(
                "dialog.translation_api.openai.model_not_selected",
                &[("model", &model), ("endpoint", &known.name)],
            ),
            false,
        )),
        Some(_) => None,
    }
}

fn labelled(k: &Kit, label: String, control: El) -> El {
    row()
        .w_full()
        .gap(12.0)
        .items_center()
        .child(rune::text(label).font(k.ty.ui).color(k.c.text_base).grow(1.0).wrap())
        .child(control)
}

fn model_fields(s: &State, k: &Kit, popups: &mut Vec<El>, body: &mut Vec<El>) {
    let data = &s.features.settings.custom.integrations.translation;
    let label = i18n::display("dialog.translation_api.openai.model");
    let current = data
        .assigned()
        .map(|(endpoint, model)| format!("{endpoint}\n{model}"))
        .unwrap_or_default();
    let picker = rows::select(
        k,
        s,
        popups,
        "translation-model",
        &label,
        model_items(data),
        &current,
        |s, value, _tx| {
            let (endpoint, model) = value.split_once('\n').unwrap_or_default();
            let draft = super::translation::data(s);
            draft.endpoint = endpoint.to_owned();
            draft.model = model.to_owned();
            if !draft.effort.is_empty() && !draft.efforts().contains(&draft.effort) {
                draft.effort.clear();
            }
        },
    );
    body.push(labelled(k, label, picker));
    body.push(rows::note(k, &i18n::display("dialog.translation_api.openai.model_description")));
    if let Some((words, failing)) = assignment_note(data) {
        let note = rows::note(k, &words);
        body.push(if failing { note.color(k.c.danger.icon) } else { note });
    }
    let efforts = data.efforts();
    if !efforts.is_empty() {
        let label = i18n::display("dialog.translation_api.openai.reasoning_effort");
        let unset =
            i18n::display("dialog.translation_api.openai.reasoning_effort_provider_default");
        let current =
            if efforts.contains(&data.effort) { data.effort.clone() } else { String::new() };
        let items = std::iter::once((String::new(), unset))
            .chain(efforts.into_iter().map(|effort| (effort.clone(), effort)))
            .collect();
        let picker = rows::select(
            k,
            s,
            popups,
            "translation-effort",
            &label,
            items,
            &current,
            |s, value, _tx| super::translation::data(s).effort = value,
        );
        body.push(labelled(k, label, picker));
    }
    let label = i18n::display("dialog.translation_api.openai.prompt_optional");
    body.push(rune::text(label.clone()).font(k.ty.ui).color(k.c.text_base));
    body.push(rows::note(
        k,
        &i18n::display("dialog.translation_api.openai.prompt_optional_description"),
    ));
    body.push(
        TextArea::new(&data.prompt)
            .label(label)
            .rows(4)
            .width(None)
            .on_edit(|s: &mut State| &mut super::translation::data(s).prompt)
            .build(k)
            .key("translation-prompt"),
    );
}

fn footer(k: &Kit, data: &Data) -> El {
    let mut buttons = row().w_full().gap(8.0).items_center();
    if data.provider == "openai" {
        buttons = buttons.child(rows::button(
            k,
            "translation-endpoints",
            &i18n::display("assistant.runtime.manage_endpoints"),
            |s, _tx| {
                s.features.settings.custom.open = Open::None;
                s.ui.open = Some("tool:llm-endpoints".into());
            },
        ));
    }
    let guide = match data.provider.as_str() {
        "google" => Some(
            "https://translatepress.com/docs/automatic-translation/generate-google-api-key/",
        ),
        "deepl" => Some("https://www.deepl.com/pro-api"),
        _ => None,
    };
    if let Some(url) = guide {
        buttons = buttons.child(rows::button(
            k,
            "translation-guide",
            &i18n::display("dialog.translation_api.guide"),
            move |s, tx| {
                if let Err(error) = tx.open_url(url) {
                    s.ui.toasts.error(error.to_string());
                }
            },
        ));
    }
    buttons = buttons.child(rune::spacer());
    if data.busy {
        buttons = buttons.child(Spinner::new().build(k));
    } else if data.provider != "google" {
        buttons = buttons.child(rows::button(
            k,
            "translation-test",
            &i18n::display("dialog.translation_api.test"),
            test,
        ));
    }
    buttons.child(rows::button(
        k,
        "translation-save",
        &i18n::display("dialog.translation_api.save"),
        store,
    ))
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.settings.custom.integrations.translation;
    let mut popups = Vec::new();
    let mut body = vec![rows::note(k, &i18n::display("dialog.translation_api.description"))];

    let label = i18n::display("view.settings.appearance.appearance.bio_language");
    let languages = i18n::LANGUAGES
        .iter()
        .map(|language| (language.0.to_owned(), language.1.to_owned()))
        .collect();
    let picker = rows::select(
        k,
        s,
        &mut popups,
        "translation-language",
        &label,
        languages,
        &data.lang,
        |s, value, _tx| super::translation::data(s).lang = value,
    );
    body.push(labelled(k, label, picker));

    let label = i18n::display("dialog.translation_api.mode");
    let providers = PROVIDERS
        .iter()
        .map(|(value, key)| ((*value).to_owned(), i18n::display(key)))
        .collect();
    let picker = rows::select(
        k,
        s,
        &mut popups,
        "translation-provider",
        &label,
        providers,
        &data.provider,
        |s, value, _tx| super::translation::data(s).provider = value,
    );
    body.push(labelled(k, label, picker));

    if data.provider == "openai" {
        model_fields(s, k, &mut popups, &mut body);
    } else {
        let deepl = data.provider == "deepl";
        let label = if deepl {
            i18n::display("dialog.translation_api.deepl.api_key")
        } else {
            i18n::t("ui.settings.google_api_key", "Google API key")
        };
        let placeholder =
            if deepl { "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx:fx" } else { "AIzaSy..." };
        body.push(rows::note(k, &label));
        body.push(
            TextInput::new(&data.key)
                .label(label)
                .placeholder(placeholder)
                .secure()
                .width(None)
                .on_edit(|s: &mut State| &mut super::translation::data(s).key)
                .build(k)
                .key("translation-key"),
        );
    }
    body.push(footer(k, data));

    let title = i18n::display("dialog.translation_api.header");
    dialog(k, layer, "settings-translation", title, 640.0, body);
    layer.append(&mut popups);
}
