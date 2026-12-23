//! Telling the user when the database itself fails, whatever they were doing.

use std::time::{Duration, Instant};

use rune::{El, row, spacer};
use rune_kit::{ButtonVariant, Dialog, Kit};

use super::common::{button, words};
use crate::state::State;

const COOLDOWN: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Malformed,
    DiskFull,
    Locked,
    Io,
}

impl Category {
    pub(super) fn of(message: &str) -> Option<Self> {
        let message = message.to_lowercase();
        let has = |part: &str| message.contains(part);
        if has("database disk image is malformed") {
            Some(Self::Malformed)
        } else if has("database or disk is full") {
            Some(Self::DiskFull)
        } else if has("database is locked") || has("attempt to write a readonly database") {
            Some(Self::Locked)
        } else if has("disk i/o error") {
            Some(Self::Io)
        } else {
            None
        }
    }

    fn keys(self) -> (&'static str, &'static str) {
        match self {
            Self::Malformed => (
                "your_database_is_corrupted",
                "please_repair_or_delete_your_database_file_by_fo",
            ),
            Self::DiskFull => ("disk_full_title", "disk_full_description"),
            Self::Locked => ("database_locked_title", "database_locked_description"),
            Self::Io => ("disk_io_error_title", "disk_io_error_description"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Alerts {
    pub open: Option<Category>,
    shown: [Option<Instant>; 4],
}

impl Alerts {
    /// Opens the alert for `category` unless it was up in the last minute.
    pub(super) fn raise(&mut self, category: Category, now: Instant) {
        let last = &mut self.shown[category as usize];
        if last.is_some_and(|at| now.saturating_duration_since(at) < COOLDOWN) {
            return;
        }
        *last = Some(now);
        self.open = Some(category);
    }

    fn dismiss(&mut self, now: Instant) {
        if let Some(category) = self.open.take() {
            // The minute counts from when it was read.
            self.shown[category as usize] = Some(now);
        }
    }
}

/// Every failed host call passes through here.
pub fn sqlite_failure(s: &mut State, error: &str) {
    if let Some(category) = Category::of(error) {
        s.features.maintenance.alerts.raise(category, Instant::now());
    }
}

fn dismiss(s: &mut State) {
    s.features.maintenance.alerts.dismiss(Instant::now());
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(category) = s.features.maintenance.alerts.open else {
        return;
    };
    let (title, detail) = category.keys();
    let say = |key: &str| words(&format!("repository.sqlite_repository.modal.{key}"));
    let ok = button(
        k,
        "sqlite-ok",
        &crate::i18n::display("dialog.alertdialog.ok"),
        ButtonVariant::Contrast,
        |s, _tx| dismiss(s),
    );
    Dialog::new("maintenance-sqlite", say(title))
        .open(true)
        .width(440.0)
        .fit()
        .description(say(detail))
        .child(row().w_full().px(16.0).pb(16.0).child(spacer()).child(ok))
        .on_close(dismiss)
        .build(k, layer);
}
