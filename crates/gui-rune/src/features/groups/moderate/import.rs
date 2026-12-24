//! Banning a pasted list of users. The host runs it and reports as it goes, so
//! closing the dialog does not stop it.

use std::sync::LazyLock;

use regex::Regex;
use rune::{El, TextEdit, col, el, row, text};
use rune_kit::{ButtonVariant, Dialog, Kit, TextArea};
use serde_json::{Value, json};

use super::{Tab, load};
use crate::features::groups::host::{self, str_of};
use crate::features::groups::widgets::{button, dialog_body, note, scrolling};
use crate::i18n;
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub struct Import {
    pub text: TextEdit,
    /// The host's latest status for this group.
    pub status: Value,
    pub errors: Vec<String>,
    /// Set when nothing could be started.
    pub message: String,
}

impl Import {
    #[must_use]
    pub fn active(&self) -> bool {
        matches!(str_of(&self.status, "status"), "running" | "cancelling")
    }
}

/// Every user id in `text`, once each.
#[must_use]
pub fn user_ids(text: &str) -> Vec<String> {
    static ID: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new("usr_[0-9A-Fa-f]{8}-(?:[0-9A-Fa-f]{4}-){3}[0-9A-Fa-f]{12}").ok()
    });
    let mut ids: Vec<String> = Vec::new();
    for found in ID.iter().flat_map(|id| id.find_iter(text)) {
        if !ids.iter().any(|id| id == found.as_str()) {
            ids.push(found.as_str().to_owned());
        }
    }
    ids
}

pub fn open(s: &mut State) {
    s.features.groups.moderate.import = Some(Import::default());
    s.features.groups.moderate.import_seen.clear();
    // Picks up an import that is still running for this group.
    s.backend.blocking(
        "app__group_ban_import_status",
        |host| serde_json::to_value(host.group_ban_import_status()).map_err(|e| e.to_string()),
        |s, result: Result<Value, String>, _| {
            if let Ok(status) = result {
                let running = matches!(str_of(&status, "status"), "running" | "cancelling");
                if running {
                    apply(s, &status);
                }
            }
        },
    );
}

/// Takes a status from the host, for the dialog of its group.
pub fn apply(s: &mut State, status: &Value) {
    let moderate = &mut s.features.groups.moderate;
    let Some(import) = &mut moderate.import else {
        return;
    };
    if str_of(status, "groupId") != moderate.group_id {
        return;
    }
    let was_active = import.active();
    for item in status["items"].as_array().into_iter().flatten() {
        if str_of(item, "state") != "failed" {
            continue;
        }
        let key = format!("{}:{}", status["runId"], str_of(item, "userId"));
        if moderate.import_seen.insert(key) {
            import.errors.push(format!("{}: {}", str_of(item, "userId"), str_of(item, "message")));
        }
    }
    import.status = status.clone();
    let succeeded = status["succeeded"].as_u64().unwrap_or(0);
    if was_active && !import.active() && succeeded > 0 {
        load::tab(s, Tab::Bans);
    }
}

pub fn start(s: &mut State) {
    let moderate = &mut s.features.groups.moderate;
    let Some(import) = &mut moderate.import else {
        return;
    };
    let ids = user_ids(&import.text.text);
    if ids.is_empty() {
        import.message = i18n::display("dialog.group_member_moderation.import_bans_no_ids_found");
        return;
    }
    import.message.clear();
    import.status = json!({ "status": "running", "total": ids.len(), "processed": 0 });
    let input = json!({ "groupId": moderate.group_id, "userIds": ids });
    s.backend.blocking(
        "app__group_ban_import_start",
        move |host| {
            let status = host.group_ban_import_start(host::input(input)?).map_err(|e| e.to_string())?;
            serde_json::to_value(status).map_err(|e| e.to_string())
        },
        |s, result: Result<Value, String>, _| match result {
            Ok(status) => apply(s, &status),
            Err(error) => {
                if let Some(import) = &mut s.features.groups.moderate.import {
                    import.status = Value::Null;
                    import.message = error;
                }
            }
        },
    );
}

pub fn cancel(s: &mut State) {
    s.backend.blocking(
        "app__group_ban_import_cancel",
        |host| serde_json::to_value(host.group_ban_import_cancel()).map_err(|e| e.to_string()),
        |s, result: Result<Value, String>, _| match result {
            Ok(status) => apply(s, &status),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn progress(k: &Kit, import: &Import) -> Option<El> {
    let status = &import.status;
    let count = |key: &str| status[key].as_u64().unwrap_or(0);
    let total = count("total");
    let numbers = [("success", count("succeeded").to_string()), ("total", total.to_string())];
    let numbers: Vec<(&str, &str)> = numbers.iter().map(|(key, value)| (*key, value.as_str())).collect();
    let label = match str_of(status, "status") {
        "running" | "cancelling" => format!(
            "{} {}/{total}",
            i18n::display("dialog.group_member_moderation.progress"),
            (count("processed") + 1).min(total)
        ),
        "completed" => i18n::display_with("dialog.group_member_moderation.import_bans_done", &numbers),
        "cancelled" => {
            i18n::display_with("dialog.group_member_moderation.import_bans_cancelled", &numbers)
        }
        _ => return None,
    };
    let done = count("processed") as f32 / total.max(1) as f32;
    let width = 472.0;
    let track = el()
        .size(width, 6.0)
        .radius(3.0)
        .fill(k.c.surface_raised)
        .child(el().absolute(0.0, 0.0).size(width * done.clamp(0.0, 1.0), 6.0).radius(3.0).fill(k.c.bg_accent));
    Some(col().w_full().gap(4.0).child(text(label).font(k.ty.small).color(k.c.text_base)).child(track))
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(import) = &s.features.groups.moderate.import else {
        return;
    };
    let area = TextArea::new(&import.text)
        .rows(8)
        .width(None)
        .label(i18n::display("dialog.group_member_moderation.import_bans"))
        .placeholder(i18n::display("dialog.group_member_moderation.import_bans_placeholder"))
        .on_edit(|s: &mut State| {
            // The dialog is open whenever its text is edited.
            &mut s.features.groups.moderate.import.get_or_insert_default().text
        })
        .build(k)
        .key("ban-import-text");
    let warning = i18n::display("dialog.group_member_moderation.import_bans_warning");
    let mut body = col().w_full().gap(10.0).child(note(k, &warning).color(k.c.danger.fg)).child(area);
    if !import.message.is_empty() {
        body = body.child(note(k, &import.message).color(k.c.danger.fg));
    }
    body = body.children(progress(k, import));
    if !import.errors.is_empty() {
        let errors = note(k, &import.errors.join("\n"));
        body = body.child(scrolling("ban-import-errors", 120.0, errors));
        body = body.child(button(
            k,
            "ban-import-clear",
            &i18n::display("dialog.group_member_moderation.import_bans_clear_errors"),
            ButtonVariant::Neutral,
            |s, _| {
                if let Some(import) = &mut s.features.groups.moderate.import {
                    import.errors.clear();
                }
            },
        ));
    }
    let action = if import.active() {
        let label = i18n::display("common.actions.cancel");
        button(k, "ban-import-cancel", &label, ButtonVariant::Neutral, |s, _| cancel(s))
            .disabled(str_of(&import.status, "status") == "cancelling")
    } else {
        let label = i18n::display("dialog.group_member_moderation.import_bans_start");
        button(k, "ban-import-start", &label, ButtonVariant::Danger, |s, _| start(s))
            .disabled(import.text.text.trim().is_empty())
    };
    body = body.child(row().w_full().justify_end().child(action));
    Dialog::new("ban-import", i18n::display("dialog.group_member_moderation.import_bans"))
        .open(true)
        .description(i18n::display("dialog.group_member_moderation.import_bans_description"))
        .width(520.0)
        .fit()
        .child(dialog_body("ban-import-body", body))
        .on_close(|s: &mut State| s.features.groups.moderate.import = None)
        .build(k, layer);
}
