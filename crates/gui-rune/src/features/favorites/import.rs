//! Importing a world collection somebody shared.

use rune::{col, row, text, El, TextEdit, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, TextInput};
use serde_json::Value;
use vrcx_0_application::collections::SharedCollectionImportStartInput;
use vrcx_0_application_core::FavoriteEntityKind;

use crate::i18n;
use crate::state::State;

/// The question asked before importing, and then the run it started.
#[derive(Debug, Clone, Default)]
pub struct Import {
    pub world_ids: Vec<String>,
    pub name: TextEdit,
    pub busy: bool,
    /// The run being waited for.
    pub run_id: Option<String>,
}

fn say(key: &str) -> String {
    i18n::display(key)
}

fn failed(s: &mut State, detail: &str, fallback: &str) {
    let detail = detail.trim();
    let message = if detail.is_empty() { say(fallback) } else { detail.to_owned() };
    s.ui.toasts.error(message);
}

pub fn open(s: &mut State, code: &str) {
    let code = code.trim().to_owned();
    if !crate::collectionshare::is_shortcode(Some(&code)) {
        return;
    }
    let asked = code.clone();
    s.backend.call(
        "app__share_collection_preview",
        move |host| async move {
            host.preview_shared_collection(&asked)
                .await
                .map(|preview| (preview.title, preview.world_ids))
        },
        move |s, result: Result<(String, Vec<String>), String>, _| match result {
            Ok((_, world_ids)) if world_ids.is_empty() => {
                s.ui.toasts.error(say("deep_link.import_collection.toast.empty"));
            }
            Ok((title, world_ids)) => {
                let name = if title.is_empty() { code } else { title };
                s.features.favorites.import = Some(Import {
                    world_ids,
                    name: TextEdit::new(name),
                    ..Import::default()
                });
            }
            Err(error) => failed(s, &error, "deep_link.import_collection.toast.preview_failed"),
        },
    );
}

fn confirm(s: &mut State, _tx: &mut Tx) {
    let Some(import) = s.features.favorites.import.as_mut().filter(|it| !it.busy) else {
        return;
    };
    let group_name = import.name.text.trim().to_owned();
    if group_name.is_empty() {
        return;
    }
    import.busy = true;
    let world_ids = import.world_ids.clone();
    let wanted = group_name.clone();
    s.backend.blocking(
        "app__favorite_local_snapshot",
        move |host| {
            host.local_data()
                .favorite_snapshot(FavoriteEntityKind::World)
                .map(|snapshot| snapshot.groups.iter().any(|group| group.name == wanted))
                .map_err(|error| error.to_string())
        },
        move |s, result: Result<bool, String>, _| match result {
            Ok(false) => start(s, world_ids, group_name),
            Ok(true) => {
                if let Some(import) = s.features.favorites.import.as_mut() {
                    import.busy = false;
                }
                s.ui.toasts.error(i18n::display_with(
                    "deep_link.import_collection.prompt.name_already_exists",
                    &[("name", &group_name)],
                ));
            }
            Err(error) => {
                s.features.favorites.import = None;
                failed(s, &error, "deep_link.import_collection.toast.import_failed");
            }
        },
    );
}

fn start(s: &mut State, world_ids: Vec<String>, group_name: String) {
    let input = SharedCollectionImportStartInput { world_ids, group_name };
    s.backend.blocking(
        "app__shared_collection_import_start",
        move |host| {
            let status = host
                .start_shared_collection_import(input)
                .map_err(|error| error.to_string())?;
            serde_json::to_value(status).map_err(|error| error.to_string())
        },
        |s, result: Result<Value, String>, _| match result {
            Ok(started) => {
                if let Some(import) = s.features.favorites.import.as_mut() {
                    import.run_id = started["runId"].as_str().map(str::to_owned);
                }
                // A short run can end before its event is heard.
                status(s, &started);
            }
            Err(error) => {
                s.features.favorites.import = None;
                failed(s, &error, "deep_link.import_collection.toast.import_failed");
            }
        },
    );
}

/// A `sharedCollectionImportStatus` event.
pub fn status(s: &mut State, payload: &Value) {
    let ours = s.features.favorites.import.as_ref().is_some_and(|import| {
        import.run_id.is_some() && import.run_id.as_deref() == payload["runId"].as_str()
    });
    let state = payload["status"].as_str().unwrap_or_default();
    if !ours || !matches!(state, "completed" | "cancelled" | "error") {
        return;
    }
    s.features.favorites.import = None;
    let imported = payload["imported"].as_u64().unwrap_or_default();
    if state != "completed" || imported == 0 {
        let error = payload["lastError"].as_str().unwrap_or_default();
        failed(s, error, "deep_link.import_collection.toast.import_failed");
        return;
    }
    s.ui.toasts.success(i18n::display_with(
        "deep_link.import_collection.toast.import_success",
        &[
            ("count", &imported.to_string()),
            ("title", payload["groupName"].as_str().unwrap_or_default()),
        ],
    ));
    let lost = payload["failed"].as_u64().unwrap_or_default();
    if lost > 0 {
        s.ui.toasts.error(i18n::display_with(
            "deep_link.import_collection.toast.import_partial_failed",
            &[("count", &lost.to_string())],
        ));
    }
    super::data::reload_loaded(s);
}

fn close(s: &mut State) {
    s.features.favorites.import = None;
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(import) = &s.features.favorites.import else { return };
    // Once started the run goes on by itself and ends with a toast.
    if import.run_id.is_some() {
        return;
    }
    let field = TextInput::new(&import.name)
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit {
            &mut s.features.favorites.import.get_or_insert_with(Import::default).name
        })
        .on_submit(confirm)
        .build(k)
        .key("import-name");
    let description = i18n::display_with(
        "deep_link.import_collection.prompt.description",
        &[("count", &import.world_ids.len().to_string())],
    );
    let buttons = row()
        .justify_end()
        .gap(8.0)
        .child(
            Button::new(say("deep_link.import_collection.confirm.cancel"))
                .variant(ButtonVariant::Neutral)
                .on_press(close)
                .build(k),
        )
        .child(
            Button::new(say("deep_link.import_collection.confirm.confirm"))
                .variant(ButtonVariant::Contrast)
                .disabled(import.busy)
                .on_press_tx(confirm)
                .build(k)
                .key("import-confirm"),
        );
    let body = col()
        .px(16.0)
        .py(16.0)
        .gap(12.0)
        .child(text(description).font(k.ty.ui).color(k.c.text_muted).wrap())
        .child(field)
        .child(buttons);
    Dialog::new("favorite-shared-import", say("deep_link.import_collection.prompt.title"))
        .open(true)
        .width(420.0)
        .fit()
        .child(body)
        .on_close(close)
        .build(k, layer);
}
