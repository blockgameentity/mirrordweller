//! Backups of VRChat's registry settings: the dialog's actions and the check
//! made when the app starts.

use std::path::PathBuf;

use rune::{TextEdit, Tx};
use serde_json::Value;
use vrcx_0_application_game::RegistryBackupMaintenanceMode;
use vrcx_0_host_desktop::host_capabilities::{HostCapability, require_host_capability};

use super::common::{self, str_at, words, with};
use super::pick;
use crate::state::State;
use crate::ui::Confirm;

pub(super) const AUTO_BACKUP: &str = "vrcRegistryAutoBackup";
pub(super) const ASK_RESTORE: &str = "vrcRegistryAskRestore";
const DIALOG: &str = "maintenance:registry-backup";

#[derive(Debug, Clone)]
pub(super) struct Registry {
    pub backups: Vec<Value>,
    /// The picked backup's key.
    pub selected: String,
    pub auto_backup: bool,
    pub ask_restore: bool,
    pub status: String,
    pub busy: bool,
    /// The name of a new backup while it is asked for.
    pub naming: Option<TextEdit>,
    /// The automatic check is under way.
    pub checking: bool,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            backups: Vec::new(),
            selected: String::new(),
            auto_backup: true,
            ask_restore: true,
            status: String::new(),
            busy: false,
            naming: None,
            checking: false,
        }
    }
}

fn data(s: &mut State) -> &mut Registry {
    &mut s.features.maintenance.registry
}

/// Closes the dialog with the reason when this system has no VRChat registry.
pub(super) fn gate(s: &mut State, capability: HostCapability) -> bool {
    match require_host_capability(capability) {
        Ok(()) => true,
        Err(error) => {
            s.ui.toasts.error(error.to_string());
            super::close(s);
            false
        }
    }
}

pub(super) fn load(s: &mut State) {
    data(s).naming = None;
    if s.backend.is_online() && !gate(s, HostCapability::RegistryPrefs) {
        return;
    }
    s.backend.blocking(
        "appConfigListValues",
        |host| common::read_config(host, [AUTO_BACKUP, ASK_RESTORE]),
        |s, result, _tx| {
            if let Ok([auto, ask]) = result {
                data(s).auto_backup = auto.is_none_or(|value| value != "false");
                data(s).ask_restore = ask.is_none_or(|value| value != "false");
            }
        },
    );
    refresh(s);
}

pub(super) fn refresh(s: &mut State) {
    data(s).busy = true;
    data(s).status = words("common.loading");
    s.backend.blocking(
        "app__registry_backup_list",
        |host| common::json(host.registry_backup().list()),
        |s, result, _tx| listed(s, result),
    );
}

/// Takes the list every change answers with, newest first.
pub(super) fn listed(s: &mut State, result: Result<Value, String>) {
    let registry = data(s);
    registry.busy = false;
    match result {
        Ok(value) => {
            let mut backups = value.as_array().cloned().unwrap_or_default();
            backups.sort_by(|a, b| str_at(b, "date").cmp(str_at(a, "date")));
            if !backups.iter().any(|backup| backup["key"] == registry.selected.as_str()) {
                registry.selected = backups
                    .first()
                    .map_or_else(String::new, |backup| str_at(backup, "key").to_owned());
            }
            registry.status = if backups.is_empty() {
                words("common.no_data")
            } else {
                String::new()
            };
            registry.backups = backups;
        }
        Err(error) => registry.status = error,
    }
}

fn set_flag(s: &mut State, key: &'static str, on: bool) {
    s.backend.blocking(
        "appConfigSetValues",
        move |host| common::write_config(host, vec![(key, on.to_string())]),
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub(super) fn set_auto_backup(s: &mut State, _tx: &mut Tx) {
    let on = !data(s).auto_backup;
    data(s).auto_backup = on;
    set_flag(s, AUTO_BACKUP, on);
}

pub(super) fn set_ask_restore(s: &mut State, _tx: &mut Tx) {
    let on = !data(s).ask_restore;
    data(s).ask_restore = on;
    set_flag(s, ASK_RESTORE, on);
}

pub(super) fn ask_name(s: &mut State, _tx: &mut Tx) {
    data(s).naming = Some(TextEdit::new("Backup"));
}

pub(super) fn create(s: &mut State, _tx: &mut Tx) {
    let Some(name) = data(s).naming.as_ref().map(|edit| edit.text.trim().to_owned()) else {
        return;
    };
    if name.is_empty() {
        s.ui.toasts.error(words("prompt.backup_name.input_error"));
        return;
    }
    data(s).naming = None;
    data(s).busy = true;
    s.backend.blocking(
        "app__registry_backup_create",
        move |host| common::json(host.registry_backup().create(&name)),
        |s, result, _tx| {
            if let Err(error) = &result {
                s.ui.toasts.error(error.clone());
            }
            listed(s, result);
        },
    );
}

/// The picked backup's key and name.
pub(super) fn picked(registry: &Registry) -> Option<(String, String)> {
    registry
        .backups
        .iter()
        .find(|backup| backup["key"] == registry.selected.as_str())
        .map(|backup| (str_at(backup, "key").to_owned(), str_at(backup, "name").to_owned()))
}

pub(super) fn ask_delete(s: &mut State, _tx: &mut Tx) {
    let Some((key, name)) = picked(data(s)) else { return };
    let detail = format!(
        "{}: {name}",
        crate::i18n::t(
            "ui.maintenance.registry_delete_detail",
            "This backup will be deleted and cannot be recovered"
        )
    );
    let title = words("dialog.registry_backup.delete");
    let action = words("common.actions.delete");
    s.ui.confirm = Some(
        Confirm::new(title, detail, action, move |s, _tx| delete(s, key.clone())).danger(),
    );
}

fn delete(s: &mut State, key: String) {
    data(s).busy = true;
    s.backend.blocking(
        "app__registry_backup_delete",
        move |host| common::json(host.registry_backup().delete(&key)),
        |s, result, _tx| {
            match &result {
                Ok(_) => s.ui.toasts.success(words("message.registry.deleted")),
                Err(error) => s.ui.toasts.error(error.clone()),
            }
            listed(s, result);
        },
    );
}

pub(super) fn ask_restore(s: &mut State, _tx: &mut Tx) {
    let Some((key, name)) = picked(data(s)) else { return };
    let warning = crate::i18n::t(
        "ui.maintenance.registry_restore_warning",
        "VRChat's current game settings will be overwritten by this backup",
    );
    let detail = format!("{warning}: {name}");
    let title = words("dialog.registry_backup.restore");
    let action = words("dialog.registry_backup.restore");
    s.ui.confirm = Some(
        Confirm::new(title, detail, action, move |s, _tx| restore(s, key.clone())).danger(),
    );
}

fn restore(s: &mut State, key: String) {
    data(s).busy = true;
    s.backend.blocking(
        "app__registry_backup_restore",
        move |host| common::json(host.registry_backup().restore(&key)),
        |s, result, _tx| {
            data(s).busy = false;
            restored(s, result.map(|_| ()));
        },
    );
}

fn restored(s: &mut State, result: Result<(), String>) {
    match result {
        Ok(()) => s.ui.toasts.success(words("message.registry.restored")),
        Err(error) => s
            .ui
            .toasts
            .error(with("message.registry.restore_failed", &[("error", &error)])),
    }
}

pub(super) fn save_to_file(s: &mut State, _tx: &mut Tx) {
    let Some((key, _)) = picked(data(s)) else { return };
    s.backend.blocking(
        "app__registry_backup_export_prepare",
        move |host| {
            host.registry_backup()
                .prepare_export(&key)
                .map(|export| (export.file_name, export.json))
                .map_err(|error| error.to_string())
        },
        |s, result, tx| match result {
            Ok((name, json)) => {
                pick::save_file(tx, "", &name, ("JSON", "json"), move |s, path, _tx| {
                    write(s, path, json.clone());
                });
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn write(s: &mut State, path: PathBuf, json: String) {
    s.backend.blocking(
        "app__write_string_file",
        move |host| {
            host.register_host_file_access(&path);
            vrcx_0_host_desktop::shell_actions::write_string_file(&path, &json)
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(()) => s.ui.toasts.success(crate::i18n::t("ui.maintenance.file_saved", "File saved")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub(super) fn ask_import(s: &mut State, _tx: &mut Tx) {
    let detail = crate::i18n::t(
        "ui.maintenance.registry_import_warning",
        "VRChat's current game settings will be overwritten by the file you choose",
    );
    let title = words("dialog.registry_backup.restore_from_file");
    let action = words("common.actions.select");
    s.ui.confirm = Some(
        Confirm::new(title, detail, action, |_s, tx| {
            pick::open_file(tx, "", ("JSON", "json"), |s, path, _tx| import(s, path));
        })
        .danger(),
    );
}

fn import(s: &mut State, path: PathBuf) {
    data(s).busy = true;
    s.backend.blocking(
        "app__registry_backup_import",
        move |host| {
            host.register_host_file_access(&path);
            host.registry_backup()
                .import_from_file(&path)
                .map(|_| ())
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            data(s).busy = false;
            restored(s, result);
        },
    );
}

pub(super) fn ask_reset(s: &mut State, _tx: &mut Tx) {
    let detail = words("confirm.delete_vrc_registry");
    let action = words("dialog.registry_backup.reset");
    s.ui.confirm = Some(
        Confirm::new(words("confirm.title"), detail, action, |s, _tx| reset(s)).danger(),
    );
}

fn reset(s: &mut State) {
    s.backend.blocking(
        "app__delete_vrchat_registry_folder",
        |_host| {
            vrcx_0_host_desktop::vrchat_registry::delete_registry_folder()
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(()) => s.ui.toasts.success(crate::i18n::t("ui.maintenance.registry_reset", "VRChat registry settings deleted")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Run at startup and after an update is found: an automatic backup, and an
/// offer to restore when VRChat lost its settings.
pub(super) fn check(s: &mut State, reason: &'static str) {
    if data(s).checking || require_host_capability(HostCapability::RegistryPrefs).is_err() {
        return;
    }
    data(s).checking = true;
    s.backend.blocking(
        "app__registry_backup_maintenance_run",
        move |host| {
            common::json(
                host.registry_backup()
                    .maintenance_run(reason, RegistryBackupMaintenanceMode::Foreground),
            )
        },
        |s, result, _tx| {
            data(s).checking = false;
            if let Ok(outcome) = result {
                offer_restore(s, &outcome);
            }
        },
    );
}

pub(super) fn offer_restore(s: &mut State, outcome: &Value) {
    if outcome["restorePromptNeeded"] != true {
        return;
    }
    let date = str_at(outcome, "restorePromptBackupDate").to_owned();
    s.ui.confirm = Some(Confirm::new(
        words("service.background_maintenance.label.vrchat_registry_backup"),
        words("service.background_maintenance.description.registry_backup_restore_description"),
        words("dialog.registry_backup.restore"),
        move |s, tx| {
            s.ui.open = Some(DIALOG.into());
            super::load(s, "registry-backup", tx);
        },
    ));
    s.backend.blocking(
        "app__registry_backup_restore_prompt_acknowledge",
        move |host| {
            host.acknowledge_registry_backup_restore_prompt(&date)
                .map(|_| ())
                .map_err(|error| error.to_string())
        },
        |_s, _result, _tx| {},
    );
}
