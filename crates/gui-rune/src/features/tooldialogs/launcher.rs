//! Apps started alongside VRChat: the list, the entry being edited, saving.

use std::path::PathBuf;

use rune::{TextEdit, Tx};
use serde::Deserialize;
use serde_json::Value;
use vrcx_0_host_desktop::auto_launch::{
    AppLauncherEntry, AppLauncherEntryKind, AppLauncherPickedTarget, picked_app_launcher_target,
};
use vrcx_0_host_desktop::host_capabilities::{HostCapability, require_host_capability_supported};

use super::frame::words;
use super::launcher_model::{delay_of, fresh, normalize, retarget};
use crate::backend::Host;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Run {
    pub entry_id: String,
    pub status: String,
    pub error: Option<String>,
    pub os_error_code: Option<i32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Session {
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Snapshot {
    pub enabled: bool,
    pub entries: Vec<AppLauncherEntry>,
    pub active_session: Option<Session>,
}

impl Snapshot {
    /// The newest run of an entry in the current session.
    pub(super) fn run(&self, entry_id: &str) -> Option<&Run> {
        self.active_session.as_ref()?.runs.iter().rev().find(|run| run.entry_id == entry_id)
    }
}

/// The entry on the right, with what has been typed into it.
#[derive(Debug, Clone)]
pub(super) struct Draft {
    pub entry: AppLauncherEntry,
    pub name: TextEdit,
    pub args: TextEdit,
    pub delay: TextEdit,
}

impl Draft {
    pub(super) fn new(entry: AppLauncherEntry) -> Self {
        Self {
            name: TextEdit::new(entry.name.clone()),
            args: TextEdit::new(entry.args.clone()),
            delay: TextEdit::new(entry.launch_delay_seconds.to_string()),
            entry,
        }
    }

    /// Takes the saved entry without undoing what has been typed since: only a
    /// field still showing the old value is rewritten.
    pub(super) fn adopt(&mut self, entry: AppLauncherEntry) {
        if self.name.text == self.entry.name && entry.name != self.entry.name {
            self.name = TextEdit::new(entry.name.clone());
        }
        if self.args.text == self.entry.args && entry.args != self.entry.args {
            self.args = TextEdit::new(entry.args.clone());
        }
        let delay = self.entry.launch_delay_seconds;
        if delay_of(&self.delay.text) == delay && entry.launch_delay_seconds != delay {
            self.delay = TextEdit::new(entry.launch_delay_seconds.to_string());
        }
        self.entry = entry;
    }

    /// The entry as it would be saved.
    pub(super) fn built(&self) -> AppLauncherEntry {
        let mut entry = self.entry.clone();
        entry.name = self.name.text.clone();
        entry.args = self.args.text.clone();
        entry.launch_delay_seconds = delay_of(&self.delay.text);
        normalize(entry)
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Launcher {
    pub load: Load,
    pub saving: bool,
    pub snapshot: Snapshot,
    pub draft: Option<Draft>,
    /// Takes the keystrokes of a field whose entry has gone.
    pub spare: TextEdit,
}

fn supported() -> Result<(), String> {
    for capability in [HostCapability::GameProcessMonitor, HostCapability::GameLaunch] {
        require_host_capability_supported(capability).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn decode(snapshot: impl serde::Serialize) -> Result<Snapshot, String> {
    serde_json::to_value(snapshot)
        .and_then(serde_json::from_value)
        .map_err(|error| error.to_string())
}

pub(super) fn load(s: &mut State) {
    s.features.tooldialogs.launcher = Launcher { load: Load::Loading, ..Launcher::default() };
    s.backend.blocking(
        "app__app_launcher_snapshot_get",
        |host| {
            supported()?;
            decode(host.app_launcher_snapshot())
        },
        |s, result, _tx| match result {
            Ok(snapshot) => {
                let data = &mut s.features.tooldialogs.launcher;
                data.load = Load::Ready;
                data.draft = snapshot.entries.first().cloned().map(Draft::new);
                data.snapshot = snapshot;
            }
            Err(error) => {
                s.features.tooldialogs.launcher.load = Load::Failed(format!(
                    "{} {error}",
                    words("dialog.app_launcher.toast.load_failed")
                ));
            }
        },
    );
}

/// Reads what is really stored after a save that failed.
fn reread(s: &mut State) {
    s.backend.blocking(
        "app__app_launcher_snapshot_get",
        |host| decode(host.app_launcher_snapshot()),
        |s, result, _tx| {
            if let Ok(snapshot) = result {
                take(&mut s.features.tooldialogs.launcher, snapshot);
            }
        },
    );
}

/// Keeps the editor on an entry that still exists.
fn take(data: &mut Launcher, snapshot: Snapshot) {
    let gone = data
        .draft
        .as_ref()
        .is_some_and(|draft| !snapshot.entries.iter().any(|entry| entry.id == draft.entry.id));
    if gone || data.draft.is_none() {
        data.draft = snapshot.entries.first().cloned().map(Draft::new);
    }
    data.snapshot = snapshot;
}

pub(super) fn on_snapshot(s: &mut State, payload: &Value) {
    if s.features.tooldialogs.loaded != Some("app-launcher") {
        return;
    }
    let data = &mut s.features.tooldialogs.launcher;
    match serde_json::from_value::<Snapshot>(payload["snapshot"].clone()) {
        Ok(snapshot) => take(data, snapshot),
        Err(error) => s.ui.toasts.error(error.to_string()),
    }
}

/// Runs a change on the host and shows what it answers.
fn change(
    s: &mut State,
    name: &'static str,
    work: impl FnOnce(&Host) -> Result<Snapshot, String> + Send + 'static,
    then: Option<String>,
) {
    s.features.tooldialogs.launcher.saving = true;
    s.backend.blocking(
        name,
        move |host| {
            supported()?;
            work(host)
        },
        move |s, result, _tx| {
            s.features.tooldialogs.launcher.saving = false;
            match result {
                Ok(snapshot) => {
                    let data = &mut s.features.tooldialogs.launcher;
                    let open = then.or_else(|| {
                        data.draft.as_ref().map(|draft| draft.entry.id.clone())
                    });
                    let next = snapshot
                        .entries
                        .iter()
                        .find(|entry| Some(&entry.id) == open.as_ref())
                        .cloned();
                    data.draft = match (data.draft.take(), next) {
                        (Some(mut draft), Some(entry)) if draft.entry.id == entry.id => {
                            draft.adopt(entry);
                            Some(draft)
                        }
                        (_, next) => next.map(Draft::new),
                    };
                    take(data, snapshot);
                    crate::features::tools::refresh_status(s);
                }
                Err(error) => {
                    s.ui.toasts.error(format!(
                        "{} {error}",
                        words("dialog.app_launcher.toast.save_failed")
                    ));
                    // What was typed stays, and shows as unsaved again.
                    reread(s);
                }
            }
        },
    );
}

fn save(s: &mut State, entries: Vec<AppLauncherEntry>, then: Option<String>) {
    change(
        s,
        "app__app_launcher_entries_set",
        move |host| {
            let snapshot =
                host.set_app_launcher_entries(entries).map_err(|error| error.to_string())?;
            decode(snapshot)
        },
        then,
    );
}

pub(super) fn set_enabled(s: &mut State, enabled: bool) {
    change(
        s,
        "app__app_launcher_enabled_set",
        move |host| {
            decode(host.set_app_launcher_enabled(enabled).map_err(|error| error.to_string())?)
        },
        None,
    );
}

/// Saves what the editor holds, when it differs and can be saved.
pub(super) fn commit(s: &mut State) {
    let data = &s.features.tooldialogs.launcher;
    let Some(draft) = &data.draft else {
        return;
    };
    let entry = draft.built();
    if entry.name.is_empty() || entry.target.is_empty() {
        return;
    }
    let mut entries = data.snapshot.entries.clone();
    let Some(saved) = entries.iter_mut().find(|saved| saved.id == entry.id) else {
        return;
    };
    if *saved == entry {
        return;
    }
    *saved = entry;
    // Later changes must build on this one, not on what the host last said.
    s.features.tooldialogs.launcher.snapshot.entries.clone_from(&entries);
    save(s, entries, None);
}

/// Changes a choice in the editor and saves at once.
pub(super) fn set(s: &mut State, apply: impl FnOnce(&mut AppLauncherEntry)) {
    if let Some(draft) = &mut s.features.tooldialogs.launcher.draft {
        apply(&mut draft.entry);
        commit(s);
    }
}

pub(super) fn select(s: &mut State, id: &str) {
    commit(s);
    let data = &mut s.features.tooldialogs.launcher;
    data.draft =
        data.snapshot.entries.iter().find(|entry| entry.id == id).cloned().map(Draft::new);
}

pub(super) fn toggle_entry(s: &mut State, id: &str) {
    let data = &mut s.features.tooldialogs.launcher;
    let mut entries = data.snapshot.entries.clone();
    let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) else {
        return;
    };
    entry.enabled = !entry.enabled;
    if let Some(draft) = data.draft.as_mut().filter(|draft| draft.entry.id == id) {
        draft.entry.enabled = entry.enabled;
    }
    data.snapshot.entries.clone_from(&entries);
    save(s, entries, None);
}

/// Asks for a program, then hands what it is to `land`.
fn pick(
    tx: &mut Tx,
    land: impl FnOnce(&mut State, AppLauncherPickedTarget) + Send + 'static,
) {
    let filters: &[(&str, &[&str])] = if cfg!(windows) {
        &[(&crate::i18n::t("ui.shell.filter_apps", "Applications and shortcuts"), &["exe", "lnk", "url"])]
    } else {
        &[]
    };
    let options = crate::features::desktop::dialog_options("", None, filters);
    crate::features::desktop::pick_file(tx, options, move |s: &mut State, path, _tx| {
        let Some(path) = path else {
            return;
        };
        s.backend.blocking(
            "app__app_launcher_target_pick",
            move |host| {
                supported()?;
                let picked = picked_app_launcher_target(path)?;
                if picked.kind == AppLauncherEntryKind::LocalApp {
                    host.register_host_file_access(PathBuf::from(&picked.target));
                }
                Ok::<_, String>(picked)
            },
            move |s, result, _tx| match result {
                Ok(picked) => land(s, picked),
                Err(error) => s.ui.toasts.error(format!(
                    "{} {error}",
                    words("dialog.app_launcher.toast.pick_failed")
                )),
            },
        );
    });
}

pub(super) fn add(_s: &mut State, tx: &mut Tx) {
    pick(tx, |s, picked| {
        commit(s);
        let id = format!(
            "entry-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        );
        let mut entries = s.features.tooldialogs.launcher.snapshot.entries.clone();
        entries.push(fresh(id.clone(), picked));
        save(s, entries, Some(id));
    });
}

pub(super) fn browse(_s: &mut State, tx: &mut Tx) {
    pick(tx, |s, picked| {
        let Some(draft) = &mut s.features.tooldialogs.launcher.draft else {
            return;
        };
        let mut current = draft.entry.clone();
        current.args = draft.args.text.clone();
        current.launch_delay_seconds = delay_of(&draft.delay.text);
        *draft = Draft::new(retarget(&current, picked));
        commit(s);
    });
}

pub(super) fn ask_remove(s: &mut State, _tx: &mut Tx) {
    confirm_remove(s);
}

pub(super) fn confirm_remove(s: &mut State) {
    let Some(draft) = &s.features.tooldialogs.launcher.draft else {
        return;
    };
    let entry = draft.entry.clone();
    let shown = if entry.name.is_empty() { entry.target.clone() } else { entry.name.clone() };
    let id = entry.id;
    s.ui.confirm = Some(
        Confirm::new(
            words("dialog.app_launcher.remove_app"),
            super::frame::with("dialog.app_launcher.remove_confirm", &[("name", &shown)]),
            words("dialog.app_launcher.remove_app"),
            move |s: &mut State, _tx: &mut Tx| {
                let mut entries = s.features.tooldialogs.launcher.snapshot.entries.clone();
                entries.retain(|entry| entry.id != id);
                save(s, entries, None);
            },
        )
        .danger(),
    );
}
