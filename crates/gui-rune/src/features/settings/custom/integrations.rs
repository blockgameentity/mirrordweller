//! The YouTube API key and the avatar database providers, and the rows of the
//! integrations category.

use rune::{El, TextEdit, Tx, text};
use rune_kit::{IconButton, Kit, TextInput};

use super::{Open, dialog, translation, translation_view};
use crate::features::settings::{rows, save};
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;
use crate::ui::icons;

const YOUTUBE_KEY: &str = "youtubeAPIKey";
const YOUTUBE_GUIDE: &str = "https://smashballoon.com/doc/youtube-api-key/";

const ENABLED: &str = "avatarRemoteDatabase";
const LIST: &str = "VRCX_avatarRemoteDatabaseProviderList";
const SELECTED: &str = "VRCX_avatarRemoteDatabaseProvider";
const DEFAULT_PROVIDER: &str = "https://api.avtrdb.com/v3/avatar/search/vrcx";
const DROPPED: &str = "https://avtr.just-h.party/vrcx_search.php";
const REPLACED: [&str; 2] = [
    "https://api.avtrdb.com/v1/avatar/search/vrcx",
    "https://api.avtrdb.com/v2/avatar/search/vrcx",
];

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub translation: translation::Data,
    youtube: TextEdit,
    checking: bool,
    providers: Vec<TextEdit>,
}

/// Puts the stored provider list in the form every reader expects.
pub fn load(s: &mut State) {
    let prefs = &s.features.settings.prefs;
    let stored = prefs.raw(LIST).map(str::to_owned);
    let selected = prefs.str(SELECTED).trim().to_owned();
    let mut parsed: Vec<String> = stored
        .as_deref()
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_else(|| vec![DEFAULT_PROVIDER.to_owned()]);
    if !selected.is_empty() && !parsed.contains(&selected) {
        parsed.push(selected);
    }
    let list = normalize(&parsed);
    s.features.settings.custom.integrations.providers =
        list.iter().map(|url| TextEdit::new(url.clone())).collect();
    if s.features.settings.load == crate::store::Load::Ready && (stored.is_none() || list != parsed)
    {
        store_list(s, &list);
    }
}

fn normalize(values: &[String]) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for value in values {
        let value = value.trim();
        if value.is_empty() || value == DROPPED {
            continue;
        }
        let value = if REPLACED.contains(&value) { DEFAULT_PROVIDER } else { value };
        if !list.iter().any(|known| known == value) {
            list.push(value.to_owned());
        }
    }
    list
}

fn store_list(s: &mut State, list: &[String]) {
    match serde_json::to_string(list) {
        Ok(json) => save::save(s, LIST, json),
        Err(error) => s.ui.toasts.error(error.to_string()),
    }
}

/// Saves the list, whether the database is used and which one is selected.
fn store_providers(s: &mut State, enabled: bool) {
    let typed: Vec<String> = s
        .features
        .settings
        .custom
        .integrations
        .providers
        .iter()
        .map(|edit| edit.text.clone())
        .collect();
    let list = normalize(&typed);
    let Ok(json) = serde_json::to_string(&list) else { return };
    let kept = s.features.settings.prefs.str(SELECTED).trim().to_owned();
    let selected = if list.contains(&kept) {
        kept
    } else {
        list.first().cloned().unwrap_or_default()
    };
    let enabled = enabled && !list.is_empty();
    save::save_many(
        s,
        vec![
            (LIST.to_owned(), json),
            (ENABLED.to_owned(), enabled.to_string()),
            (SELECTED.to_owned(), selected),
        ],
    );
}

fn enabled(s: &State) -> bool {
    s.features.settings.prefs.bool(ENABLED)
}

fn open_youtube(s: &mut State, _tx: &mut Tx) {
    let key = s.features.settings.prefs.str(YOUTUBE_KEY);
    s.features.settings.custom.integrations.youtube = TextEdit::new(key);
    s.features.settings.custom.open = Open::Youtube;
}

fn store_youtube(s: &mut State, key: String, tx: &mut Tx) {
    let message = if key.is_empty() {
        "dialog.youtube_api.msg_removed"
    } else {
        "dialog.youtube_api.msg_settings_saved"
    };
    save::save_then(s, vec![(YOUTUBE_KEY.to_owned(), key)], move |s, _tx| {
        s.ui.toasts.success(i18n::display(message));
    });
    let _ = tx;
    s.features.settings.custom.open = Open::None;
}

/// Saves the key after checking that it can read a video.
fn save_youtube(s: &mut State, tx: &mut Tx) {
    let data = &mut s.features.settings.custom.integrations;
    let key = data.youtube.text.trim().to_owned();
    if data.checking {
        return;
    }
    if key.is_empty() {
        store_youtube(s, key, tx);
        return;
    }
    data.checking = true;
    let asked = key.clone();
    s.backend.call(
        "app__external_api_youtube_video_metadata_get",
        move |host| async move {
            let response = host
                .external_api()
                .youtube_video_metadata("dQw4w9WgXcQ".to_owned(), asked)
                .await
                .map_err(|error| error.to_string())?;
            let body = serde_json::to_value(&response).map_err(|error| error.to_string())?;
            Ok::<bool, String>(video_found(&body))
        },
        move |s, result, tx| {
            s.features.settings.custom.integrations.checking = false;
            match result {
                Ok(true) => store_youtube(s, key, tx),
                Ok(false) => {
                    s.ui.toasts.error(i18n::display("dialog.youtube_api.msg_test_failed"));
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Whether the answer is a 200 that names at least one video. The body may
/// arrive as text or already parsed.
fn video_found(response: &serde_json::Value) -> bool {
    let data = &response["data"];
    let parsed = data.as_str().and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
    let body = parsed.as_ref().unwrap_or(data);
    response["status"].as_i64() == Some(200)
        && body["items"].as_array().is_some_and(|items| !items.is_empty())
}

#[must_use]
pub fn row(s: &State, k: &Kit, entry: &Entry) -> Option<El> {
    let label = i18n::display(entry.label_key);
    let detail = entry.description_key.map(i18n::display);
    let edit = i18n::display("common.actions.configure");
    let control = match entry.id {
        "integrations.youtube.api-key" => rows::button(k, "youtube-key", &edit, open_youtube),
        "integrations.translation.api-key" => {
            rows::button(k, "translation-config", &edit, translation::open)
        }
        "integrations.remote-database.enabled" => {
            let on = enabled(s) && !s.features.settings.custom.integrations.providers.is_empty();
            rows::switch(k, "switch:avatar-database", &label, on, |s, value, _tx| {
                store_providers(s, value);
            })
        }
        "integrations.remote-database.providers" => {
            rows::button(k, "avatar-providers", &edit, |s, _tx| {
                load(s);
                s.features.settings.custom.open = Open::Providers;
            })
        }
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

pub fn youtube(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.settings.custom.integrations;
    let title = i18n::display("dialog.youtube_api.header");
    let field = TextInput::new(&data.youtube)
        .label(title.clone())
        .placeholder(i18n::display("dialog.youtube_api.placeholder"))
        .secure()
        .width(None)
        .on_edit(|s: &mut State| &mut s.features.settings.custom.integrations.youtube)
        .on_submit(save_youtube)
        .build(k)
        .key("youtube-input");
    let guide = rows::button(
        k,
        "youtube-guide",
        &i18n::display("dialog.youtube_api.guide"),
        |s, tx| {
            if let Err(error) = tx.open_url(YOUTUBE_GUIDE) {
                s.ui.toasts.error(error.to_string());
            }
        },
    );
    let save = if data.checking {
        rune_kit::Spinner::new().build(k)
    } else {
        rows::primary(k, "youtube-save", &i18n::display("dialog.youtube_api.save"), save_youtube)
    };
    let body = vec![
        rows::note(k, &i18n::display("dialog.youtube_api.description")),
        field,
        rune::row().w_full().gap(8.0).child(guide).child(rune::spacer()).child(save),
    ];
    dialog(k, layer, "settings-youtube", title, 480.0, body);
}

pub fn translation(s: &State, k: &Kit, layer: &mut Vec<El>) {
    translation_view::overlay(s, k, layer);
}

pub fn providers(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let title = i18n::display("dialog.avatar_database_provider.header");
    let name =
        i18n::display("view.settings.advanced.advanced.remote_database.avatar_database_provider");
    let remove = i18n::display("common.actions.remove");
    let list = &s.features.settings.custom.integrations.providers;
    let mut body =
        vec![rows::note(k, &i18n::display("dialog.avatar_database_provider.description"))];
    if list.is_empty() {
        body.push(rows::note(k, &i18n::display("search.avatar.no_provider")));
    }
    for (index, edit) in list.iter().enumerate() {
        let label = format!("{name} {}", index + 1);
        let field = TextInput::new(edit)
            .label(label)
            .width(None)
            .on_edit(move |s: &mut State| {
                &mut s.features.settings.custom.integrations.providers[index]
            })
            .on_submit(|s: &mut State, _tx| {
                let on = enabled(s);
                store_providers(s, on);
            })
            .on_blur(|s: &mut State, _tx| {
                let on = enabled(s);
                store_providers(s, on);
            })
            .build(k)
            .key(format!("provider:{index}"))
            .grow(1.0)
            .w(0.0);
        let delete = IconButton::new(&icons::X)
            .variant(rune_kit::IconButtonVariant::GhostMuted)
            .label(remove.clone())
            .help(remove.clone())
            .on_press_tx(move |s: &mut State, _tx| {
                let providers = &mut s.features.settings.custom.integrations.providers;
                if index < providers.len() {
                    providers.remove(index);
                    let on = enabled(s);
                    store_providers(s, on);
                }
            })
            .build(k)
            .key(format!("provider-remove:{index}"));
        body.push(
            rune::row()
                .key(format!("provider-row:{index}"))
                .w_full()
                .gap(8.0)
                .items_center()
                .child(text(format!("{}.", index + 1)).font(k.ty.small).color(k.c.text_muted))
                .child(field)
                .child(delete),
        );
    }
    let add = rows::button(
        k,
        "provider-add",
        &i18n::display("dialog.avatar_database_provider.add_provider"),
        |s, _tx| s.features.settings.custom.integrations.providers.push(TextEdit::default()),
    );
    body.push(rune::row().w_full().child(add));
    dialog(k, layer, "settings-providers", title, 520.0, body);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_provider_addresses_are_replaced_dropped_or_merged() {
        let stored = [
            DROPPED,
            REPLACED[0],
            DEFAULT_PROVIDER,
            "  ",
            " https://example.invalid/search ",
        ]
        .map(str::to_owned);
        assert_eq!(normalize(&stored), [DEFAULT_PROVIDER, "https://example.invalid/search"]);
    }

    #[test]
    fn a_youtube_key_needs_a_video_back() {
        let found = serde_json::json!({ "status": 200, "data": "{\"items\":[{}]}" });
        let empty = serde_json::json!({ "status": 200, "data": "{\"items\":[]}" });
        let refused = serde_json::json!({ "status": 403, "data": "{\"items\":[{}]}" });
        assert!(video_found(&found));
        assert!(!video_found(&empty));
        assert!(!video_found(&refused));
    }
}
