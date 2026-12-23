//! What is checked once, after the database is ready.

use super::notice::Notice;
use super::{changelog, common, datadir, registry, restore, updater};
use crate::state::State;

#[derive(Debug, Clone, Default)]
pub(super) struct Startup {
    /// The last update card, so a dismissed one stays away.
    pub offered: Option<Notice>,
}

pub(super) fn run(s: &mut State) {
    restore::take_result(s);
    datadir::check_startup(s);
    changelog::check_startup(s);
    registry::check(s, "foreground-startup");
    updates(s);
}

/// The background check may have answered before anything listened.
fn updates(s: &mut State) {
    if updater::check_disabled() {
        return;
    }
    s.backend.blocking(
        "app__app_update_download_status_get",
        |host| common::json(Ok::<_, String>(host.app_update_download_status())),
        |s, result, _tx| {
            if let Ok(status) = result {
                updater::apply_download(s, &status);
            }
        },
    );
    s.backend.call(
        "app__app_update_check_run",
        |host| async move { common::json(Ok::<_, String>(host.check_for_app_update().await)) },
        |s, result, _tx| {
            if let Ok(status) = result {
                updater::apply_status(s, &status);
            }
        },
    );
}
