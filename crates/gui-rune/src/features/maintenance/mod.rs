//! App-level dialogs and startup checks: backups and restore, updates, the
//! database, the data folder, the game's registry and config, launch options,
//! the changelog and about.

mod about;
mod about_view;
mod backup;
mod backup_auto;
mod backup_view;
mod changelog;
mod changelog_model;
mod common;
mod config;
mod config_model;
mod config_view;
mod critical;
mod database;
mod database_view;
mod demo;
mod datadir;
mod datadir_view;
mod gate;
mod launch;
mod notice;
mod pick;
mod registry;
mod registry_view;
mod restore;
mod restore_view;
mod sqlite;
mod startup;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod safety_tests;
#[cfg(all(test, target_os = "linux"))]
mod real_tests;
#[cfg(all(test, target_os = "linux"))]
mod sandbox;
mod updater;
mod updater_view;
mod upgrade_timing;

use rune::{El, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::state::State;

pub use critical::{critical_task, critical_tasks, may_exit};
pub use demo::demo;
pub use gate::{Boot, after_database, database_held};
pub use sqlite::sqlite_failure;

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The dialog whose data was asked for, so it is asked once per opening.
    loaded: Option<String>,
    /// The select open inside a dialog. `s.ui.open` holds the dialog itself.
    menu: Option<String>,
    startup: startup::Startup,
    gate: gate::Gate,
    alerts: sqlite::Alerts,
    /// A quit was refused and the reason is showing.
    exit_refused: bool,
    notices: notice::Notices,
    backup: backup::Backup,
    restore: restore::Restore,
    dir: datadir::DataDir,
    updater: updater::Updater,
    changelog: changelog::Changelog,
    registry: registry::Registry,
    config: config::ConfigForm,
    launch: launch::Launch,
    about: about::About,
    database: database::Database,
}

#[cfg(test)]
impl Slice {
    pub(crate) fn begin_upgrade_for_test(&mut self) {
        self.database.phase = database::Phase::Running(true);
    }
}

pub static FEATURE: Feature = Feature {
    overlays,
    on_event,
    ..Feature::named("maintenance")
};

const PREFIX: &str = "maintenance:";

/// Shows the dialog `name` and loads what it needs.
pub fn open(s: &mut State, name: &str, tx: &mut Tx) {
    s.ui.open = Some(format!("{PREFIX}{name}"));
    load(s, name, tx);
}

/// Loads a dialog's data, unless this opening already did.
fn load(s: &mut State, name: &str, _tx: &mut Tx) {
    if s.features.maintenance.loaded.as_deref() == Some(name) {
        return;
    }
    s.features.maintenance.loaded = Some(name.to_owned());
    s.features.maintenance.menu = None;
    match name {
        "profile-backup" => backup::load(s),
        "updater" => updater::load(s),
        "data-dir" => datadir::load(s),
        "registry-backup" => registry::load(s),
        "changelog" => changelog::load(s, None),
        "vrchat-config" => config::load(s),
        "launch-options" => launch::load(s),
        "notices" => about::load(s),
        "database" => database::check(s),
        _ => {}
    }
}

fn close(s: &mut State) {
    s.ui.open = None;
    s.features.maintenance.loaded = None;
    s.features.maintenance.menu = None;
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if let Some(name) = s.ui.open.as_deref().and_then(|open| open.strip_prefix(PREFIX)) {
        match name {
            "profile-backup" => backup_view::dialog(s, k, layer),
            "updater" => updater_view::dialog(s, k, layer),
            "data-dir" => datadir_view::dialog(s, k, layer),
            "registry-backup" => registry_view::dialog(s, k, layer),
            "changelog" => changelog::dialog(s, k, layer),
            "vrchat-config" => config_view::dialog(s, k, layer),
            "launch-options" => launch::dialog(s, k, layer),
            "notices" => about_view::dialog(s, k, layer),
            _ => {}
        }
    }
    // These appear on their own and sit above whatever is open.
    restore_view::flow(s, k, layer);
    restore_view::failed(s, k, layer);
    database_view::upgrade(s, k, layer);
    sqlite::dialog(s, k, layer);
    critical::dialog(s, k, layer);
}

/// The cards waiting for an answer.
pub(crate) fn notice_cards(s: &State, k: &Kit) -> Vec<El> {
    notice::cards(s, k)
}

fn on_event(s: &mut State, event: &Event, tx: &mut Tx) {
    match event.name.as_str() {
        "profileBackupStatus" => backup::apply_status(s, &event.payload),
        "profileRestoreProgress" => restore::progress(s, &event.payload),
        "dataDirMigration" => datadir::apply_status(s, &event.payload),
        "appUpdateStatus" => {
            updater::apply_status(s, &event.payload);
            if !gate::database_held(s) {
                registry::check(s, "foreground-update");
            }
        }
        "appUpdateDownloadProgress" => updater::apply_download(s, &event.payload),
        "appUpdateInstalled" => updater::installed(s, &event.payload, tx),
        _ => {}
    }
}
