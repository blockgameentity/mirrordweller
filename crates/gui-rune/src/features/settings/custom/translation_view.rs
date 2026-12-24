//! What the translation dialog shows.

use rune::{El, row};
use rune_kit::{Kit, Spinner, TextInput};

use super::dialog;
use super::translation::{Data, PROVIDERS, store, test};
use crate::features::settings::rows;
use crate::i18n;
use crate::state::State;

fn labelled(k: &Kit, label: String, control: El) -> El {
    row()
        .w_full()
        .gap(12.0)
        .items_center()
        .child(rune::text(label).font(k.ty.ui).color(k.c.text_base).grow(1.0).wrap())
        .child(control)
}

fn footer(k: &Kit, data: &Data) -> El {
    let mut buttons = row().w_full().gap(8.0).items_center();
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

    let deepl = data.provider == "deepl";
    let label = if deepl {
        i18n::display("dialog.translation_api.deepl.api_key")
    } else {
        i18n::t("ui.settings.google_api_key", "Google API key")
    };
    let placeholder = if deepl { "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx:fx" } else { "AIzaSy..." };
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
    body.push(footer(k, data));

    let title = i18n::display("dialog.translation_api.header");
    dialog(k, layer, "settings-translation", title, 640.0, body);
    layer.append(&mut popups);
}
