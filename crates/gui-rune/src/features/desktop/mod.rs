//! The window and what surrounds it: tray, deep links, updates, notifications and
//! native dialogs.

pub mod app;
mod appmenu;
pub mod autohide;
mod badge;
mod isolation;
pub mod links;
pub mod logging;
mod menu;
mod mode;
mod notify;
mod pick;
mod recorder;
mod restart;
mod shortcut;
mod signals;
pub mod startup;
mod tray;
pub mod update;
mod window;

pub use pick::{dialog_options, pick_file, pick_files, pick_folder, save_file};
pub use recorder::{tray_shortcut_dialog, tray_shortcut_row};
pub use restart::spawn_replacement;
pub use shortcut::set_tray_shortcut;
pub use mode::start_background;
pub use recorder::tray_binding;

use super::Feature;

pub const APP_ID: &str = "com.vrcx-0.app";

#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The tray shortcut asked for, registered or not.
    pub shortcut: Option<vrcx_0_runtime_host_desktop::tray_shortcut::TrayShortcutBinding>,
    recording: Option<Recording>,
}

/// The open recording dialog.
#[derive(Debug, Clone)]
struct Recording {
    binding: Option<vrcx_0_runtime_host_desktop::tray_shortcut::TrayShortcutBinding>,
    error: Option<&'static str>,
}

pub static FEATURE: Feature = Feature {
    ..Feature::named("desktop")
};

#[cfg(test)]
mod quit_tests;
