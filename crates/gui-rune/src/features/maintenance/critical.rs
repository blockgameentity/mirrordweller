//! Work on the user's data that closing the app would cut off.

use rune::{El, col, row, spacer};
use rune_kit::{ButtonVariant, Dialog, Kit};

use super::common::{self, button, words};
use super::database;
use super::datadir;
use super::restore::Flow;
use crate::i18n::t;
use crate::state::State;

/// The names of what is running now.
#[must_use]
pub fn critical_tasks(s: &State) -> Vec<String> {
    let data = &s.features.maintenance;
    let mut tasks = Vec::new();
    if database::critical(&data.database) {
        tasks.push(words("message.database.upgrade_in_progress_title"));
    }
    if datadir::running(&data.dir) {
        tasks.push(t("ui.maintenance.task.data_dir", "Moving the data folder"));
    }
    if matches!(data.restore.flow, Flow::Preparing) || s.features.login.restoring() {
        tasks.push(t("ui.maintenance.task.restore", "Restoring a backup"));
    }
    tasks
}

#[must_use]
pub fn critical_task(s: &State) -> bool {
    !critical_tasks(s).is_empty()
}

/// Asked before every way out. Says what is still running when it must not.
pub fn may_exit(s: &mut State) -> bool {
    let free = !critical_task(s);
    s.features.maintenance.exit_refused = !free;
    free
}

/// The answer to a refused quit, gone once the work is.
pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !s.features.maintenance.exit_refused {
        return;
    }
    let tasks = critical_tasks(s);
    if tasks.is_empty() {
        return;
    }
    let detail = t(
        "ui.maintenance.exit_refused",
        "Mirrordweller cannot close until this has finished, or your data could be damaged.",
    );
    let close = button(
        k,
        "exit-refused-ok",
        &t("ui.maintenance.keep_running", "Keep Mirrordweller open"),
        ButtonVariant::Contrast,
        |s, _tx| s.features.maintenance.exit_refused = false,
    );
    Dialog::new(
        "maintenance-exit",
        t("ui.maintenance.still_working", "Still working"),
    )
    .open(true)
    .width(420.0)
    .fit()
    .description(detail)
    .child(
        col()
            .w_full()
            .px(16.0)
            .child(common::boxed(k, tasks.into_iter().map(|task| common::note(k, task)))),
    )
    .child(row().w_full().px(16.0).pt(12.0).pb(16.0).child(spacer()).child(close))
    .on_close(|s: &mut State| s.features.maintenance.exit_refused = false)
    .build(k, layer);
}
