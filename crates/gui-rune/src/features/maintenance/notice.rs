//! Cards that wait in the corner until answered: news with one thing to do.

use rune::{El, Tx};
use rune_kit::{Kit, Toast};

use super::{backup, changelog, datadir, restore, updater};
use super::common::{self, words, with};
use crate::state::State;
use crate::ui::icons;

pub(super) const ROLLBACK: &str = "rollback";
pub(super) const CLEANUP: &str = "cleanup";
pub(super) const CHANGELOG: &str = "changelog";
pub(super) const UPDATE: &str = "update";

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Notice {
    Rollback,
    /// An old data folder left behind by a move.
    Cleanup { old: String, bytes: u64 },
    Changelog { version: String },
    Update { version: String, ready: bool },
}

impl Notice {
    fn id(&self) -> &'static str {
        match self {
            Self::Rollback => ROLLBACK,
            Self::Cleanup { .. } => CLEANUP,
            Self::Changelog { .. } => CHANGELOG,
            Self::Update { .. } => UPDATE,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Notices {
    pub list: Vec<Notice>,
}

impl Notices {
    pub(super) fn show(&mut self, notice: Notice) {
        match self.list.iter_mut().find(|known| known.id() == notice.id()) {
            Some(known) => *known = notice,
            None => self.list.push(notice),
        }
    }

    pub(super) fn rollback(&mut self) {
        self.show(Notice::Rollback);
    }

    pub(super) fn remove(&mut self, id: &str) {
        self.list.retain(|notice| notice.id() != id);
    }
}

fn dismiss(s: &mut State, id: &'static str) {
    let shown = s.features.maintenance.notices.list.iter().find(|notice| notice.id() == id);
    if let Some(Notice::Changelog { version }) = shown {
        let version = version.clone();
        changelog::mark_seen(s, version);
    }
    s.features.maintenance.notices.remove(id);
}

fn card(k: &Kit, notice: &Notice) -> El {
    let id = notice.id();
    let picture = match notice {
        Notice::Rollback => &icons::HISTORY,
        Notice::Cleanup { .. } => &icons::FOLDER,
        Notice::Changelog { .. } => &icons::SPARKLES,
        Notice::Update { .. } => &icons::DOWNLOAD,
    };
    let toast = |title: String| {
        Toast::new(format!("maintenance-notice:{id}"), title)
            .icon(k, picture)
            .on_close(move |s: &mut State| dismiss(s, id))
    };
    let toast = match notice {
        Notice::Rollback => toast(words("profile_backup.restore_completed"))
            .description(words("profile_backup.rollback_retained_description"))
            .action(k, &words("profile_backup.clear_rollback"), true, |s: &mut State, _tx| {
                backup::ask_clear_rollback(s);
            })
            .action(k, &words("profile_backup.header"), true, |s: &mut State, _tx| {
                restore::open_backup(s);
            }),
        Notice::Cleanup { old, bytes } => {
            let size = common::bytes(*bytes);
            let (old_dir, bytes) = (old.clone(), *bytes);
            toast(words("data_dir_migration.cleanup.ready_title"))
                .description(with("data_dir_migration.cleanup.ready_description", &[("path", old)]))
                .action(
                    k,
                    &with("data_dir_migration.cleanup.action_with_size", &[("size", &size)]),
                    true,
                    move |s: &mut State, _tx| datadir::ask_cleanup(s, &old_dir, bytes),
                )
        }
        Notice::Changelog { version } => {
            let shown = changelog::display_version(version);
            let version = version.clone();
            toast(with("dialog.change_log.toast_title", &[("value", &shown)]))
                .description(words("dialog.change_log.toast_description"))
                .action(k, &words("dialog.change_log.view_changes"), true, move |s: &mut State, _tx| {
                    changelog::view(s, version.clone());
                })
        }
        Notice::Update { version, ready } => {
            let shown = changelog::display_version(version);
            let title = if *ready {
                with("dialog.vrcx_updater.ready_for_update", &[("value", &shown)])
            } else {
                words("service.background_maintenance.label.vrcx_update_available")
            };
            toast(title).description(shown).action(
                k,
                &words("nav_menu.update"),
                true,
                |s: &mut State, tx: &mut Tx| updater::from_notice(s, tx),
            )
        }
    };
    toast.build(k)
}

/// Drawn by `ui::overlay` in the one toast stack, so nothing overlaps.
pub(super) fn cards(s: &State, k: &Kit) -> Vec<El> {
    // More than this would run off the smallest window; the rest follow.
    let waiting = s.features.maintenance.notices.list.iter();
    waiting.take(3).map(|notice| card(k, notice)).collect()
}
