//! Things done to files: favorite, copy, show, delete, upload and export.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rune::Tx;
use vrcx_0_host_desktop::{clipboard, shell_actions};

use super::{load, model, viewer};
use crate::i18n::display;
use crate::state::State;
use crate::ui::Confirm;

const UPLOAD_LIMIT: u64 = 10_000_000;

/// Whether this account may upload stickers, prints and screenshots.
pub fn is_vrc_plus(s: &State) -> bool {
    let Some(session) = &s.store.session else { return false };
    let user = &session.user;
    user["$isVRCPlus"].as_bool() == Some(true)
        || user["tags"]
            .as_array()
            .is_some_and(|tags| tags.iter().any(|tag| tag == "system_supporter"))
}

/// Runs a quick host action, saying what happened.
fn run(
    s: &State,
    name: &'static str,
    work: impl FnOnce(&crate::backend::Host) -> Result<(), String> + Send + 'static,
    done: Option<String>,
) {
    s.backend.blocking(name, work, move |s, result, _tx| match result {
        Ok(()) => {
            if let Some(done) = done {
                s.ui.toasts.success(done);
            }
        }
        Err(error) => s.ui.toasts.error(error),
    });
}

pub fn set_favorite(s: &mut State, path: &str, favorite: bool) {
    let path = path.to_owned();
    s.backend.blocking(
        "app__set_screenshot_favorite",
        move |host| host.screenshots().set_favorite(&path, favorite),
        |s, result, _tx| match result {
            Ok(()) => load::load_favorites(s),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn confirm_forget_missing(s: &mut State) {
    let missing = s.features.media.library.favorites.missing as usize;
    s.ui.confirm = Some(
        Confirm::new(
            display("dialog.screenshot_metadata.forget_missing_favorites_confirm_title"),
            super::pictures::counted(
                "dialog.screenshot_metadata.forget_missing_favorites_confirm_description",
                missing,
            ),
            display("dialog.screenshot_metadata.forget_missing_favorites"),
            |s: &mut State, _| {
                s.backend.blocking(
                    "app__forget_missing_screenshot_favorites",
                    |host| host.screenshots().forget_missing_favorites(),
                    |s, result, _tx| match result {
                        Ok(_) => load::load_favorites(s),
                        Err(error) => s.ui.toasts.error(error),
                    },
                );
            },
        )
        .danger(),
    );
}

/// "Feeling lucky": any picture of this folder and the ones below it.
pub fn lucky(s: &mut State, tx: &mut Tx) {
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.subsec_nanos());
    let folder = s.features.media.library.folder.clone();
    if model::is_virtual(&folder) {
        let shown = &s.features.media.grid.shown;
        let picked = (!shown.is_empty()).then(|| shown[seed as usize % shown.len()].path.clone());
        if let Some(path) = picked {
            viewer::open(s, &path, tx);
        }
        return;
    }
    s.backend.blocking(
        "app__pick_random_screenshot_in_folder_tree",
        move |host| host.screenshots().random_path_in_folder_tree(&folder),
        |s, result, tx| match result {
            Ok(Some(path)) => viewer::open(s, &path, tx),
            Ok(None) => {}
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn copy_image(s: &mut State, path: &str) {
    let path = path.to_owned();
    run(
        s,
        "app__copy_image_to_clipboard",
        move |_| clipboard::copy_image_to_clipboard(&path).map_err(|error| error.to_string()),
        Some(display("message.image.copied_to_clipboard")),
    );
}

pub fn open_folder(s: &mut State, path: &str) {
    let path = path.to_owned();
    run(
        s,
        "app__open_folder_and_select_item",
        move |_| {
            shell_actions::open_folder_and_select_item(&path, false)
                .map_err(|error| error.to_string())
        },
        None,
    );
}

pub fn upload(s: &mut State, path: &str) {
    if !is_vrc_plus(s) {
        s.ui.toasts.error(display("message.vrcplus.required"));
        return;
    }
    s.features.media.detail.uploading = true;
    let path = path.to_owned();
    let (too_large, failed) = (display("message.file.too_large"), display("message.gallery.failed"));
    s.backend.call(
        "app__vrchat_media_gallery_image_upload",
        move |host| async move {
            let size = tokio::fs::metadata(&path).await.map_err(|error| error.to_string())?.len();
            if size > UPLOAD_LIMIT {
                return Err(too_large);
            }
            let body = tokio::task::spawn_blocking(move || shell_actions::file_base64(&path))
                .await
                .map_err(|error| error.to_string())?
                .map_err(|error| error.to_string())?;
            let upload = host.vrchat_remote().upload_gallery_image(body);
            match tokio::time::timeout(Duration::from_secs(30), upload).await {
                Ok(Ok(response)) if (200..300).contains(&response.status) => Ok(()),
                Ok(Ok(response)) => Err(format!("{failed} {}", crate::answer::refused(response.status))),
                Ok(Err(error)) => Err(error.to_string()),
                Err(_) => Err(failed),
            }
        },
        |s, result: Result<(), String>, _tx| {
            s.features.media.detail.uploading = false;
            match result {
                Ok(()) => s.ui.toasts.success(display("message.gallery.uploaded")),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Asks where to put a zip of `paths`, then writes it.
pub fn export(s: &mut State, paths: Vec<String>, grouped: bool, _tx: &mut Tx) {
    if s.features.media.library.export.is_some() || paths.is_empty() {
        return;
    }
    s.backend.blocking(
        "app__export_screenshots_zip",
        move |host| host.screenshots().plan_export(&paths, grouped),
        |s, result, tx| {
            let plan = match result {
                Ok(plan) => plan,
                Err(error) => return s.ui.toasts.error(error),
            };
            let options = crate::features::desktop::dialog_options(
                "",
                Some(&plan.file_name),
                &[(&crate::i18n::t("ui.shell.filter_zip", "Zip archive"), &["zip"])],
            );
            crate::features::desktop::save_file(tx, options, move |s, target, _tx| {
                let Some(target) = target else { return };
                s.features.media.library.export = Some(
                    vrcx_0_core::screenshots::ScreenshotExportProgress {
                        running: true,
                        total_files: plan.entries.len() as u32,
                        total_bytes: plan.total_bytes,
                        ..Default::default()
                    },
                );
                s.backend.blocking(
                    "app__export_screenshots_zip_write",
                    move |host| {
                        host.register_host_file_access(&target);
                        host.screenshots().export_zip(&plan, &target)
                    },
                    |s, result, _tx| {
                        s.features.media.library.export = None;
                        match result {
                            Ok(outcome) if outcome.cancelled => s.ui.toasts.info(display(
                                "message.screenshot_metadata.export_cancelled",
                            )),
                            Ok(outcome) if outcome.skipped_files > 0 => {
                                s.ui.toasts.info(super::pictures::counted(
                                    "message.screenshot_metadata.export_partial",
                                    outcome.skipped_files as usize,
                                ));
                            }
                            Ok(outcome) => s.ui.toasts.success(super::pictures::counted(
                                "message.screenshot_metadata.export_done",
                                outcome.written_files as usize,
                            )),
                            Err(error) => s.ui.toasts.error(error),
                        }
                    },
                );
            });
        },
    );
}
