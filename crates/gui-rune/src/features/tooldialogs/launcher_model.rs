//! What an app launcher entry may hold.

use vrcx_0_host_desktop::auto_launch::{
    AppLauncherEntry, AppLauncherEntryKind, AppLauncherPickedTarget, AppLauncherRunPolicy,
    AppLauncherScope, AppLauncherStopPolicy,
};

pub(super) fn delay_of(text: &str) -> u32 {
    let value: f64 = text.trim().parse().unwrap_or(0.0);
    if value.is_finite() { value.clamp(0.0, f64::from(u32::MAX)) as u32 } else { 0 }
}

fn trimmed(value: Option<String>) -> Option<String> {
    value.map(|value| value.trim().to_owned()).filter(|value| !value.is_empty())
}

/// What an entry may hold, by its kind.
pub(super) fn normalize(mut entry: AppLauncherEntry) -> AppLauncherEntry {
    let local = entry.kind == AppLauncherEntryKind::LocalApp;
    entry.run_as_administrator = local && entry.run_as_administrator;
    entry.name = entry.name.trim().to_owned();
    entry.target = entry.target.trim().to_owned();
    if !local {
        entry.args.clear();
    }
    if !local || entry.run_as_administrator {
        entry.stop_policy = AppLauncherStopPolicy::KeepRunning;
    }
    entry.process_name = trimmed(entry.process_name);
    entry.working_directory = if local { trimmed(entry.working_directory) } else { None };
    entry
}

/// `entry` pointed at what was just chosen.
pub(super) fn retarget(
    entry: &AppLauncherEntry,
    picked: AppLauncherPickedTarget,
) -> AppLauncherEntry {
    let stays_local = picked.kind == AppLauncherEntryKind::LocalApp
        && entry.kind == AppLauncherEntryKind::LocalApp;
    let mut next = entry.clone();
    next.name = picked.name;
    next.target = picked.target;
    next.args = if stays_local { entry.args.clone() } else { String::new() };
    if picked.kind == AppLauncherEntryKind::SteamApp {
        next.stop_policy = AppLauncherStopPolicy::KeepRunning;
    }
    next.run_as_administrator = stays_local && entry.run_as_administrator;
    next.process_name = picked.process_name;
    next.working_directory = picked.working_directory;
    next.kind = picked.kind;
    normalize(next)
}

pub(super) fn fresh(id: String, picked: AppLauncherPickedTarget) -> AppLauncherEntry {
    normalize(AppLauncherEntry {
        id,
        enabled: true,
        name: picked.name,
        kind: picked.kind,
        scope: AppLauncherScope::All,
        target: picked.target,
        args: String::new(),
        launch_delay_seconds: 0,
        run_policy: AppLauncherRunPolicy::Always,
        stop_policy: AppLauncherStopPolicy::KeepRunning,
        run_as_administrator: false,
        process_name: picked.process_name,
        working_directory: None,
    })
}

