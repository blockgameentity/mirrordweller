//! Deleting pictures and the data inside them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::state::{Deleting, Mode};
use super::{load, model, viewer};
use crate::i18n::{display, display_with};
use crate::state::State;
use crate::ui::Confirm;

pub fn confirm_delete_metadata(s: &mut State, path: &str) {
    let path = path.to_owned();
    let name = model::file_name(&path).to_string();
    s.ui.confirm = Some(
        Confirm::new(
            display("dialog.screenshot_metadata.delete_metadata"),
            name,
            display("dialog.screenshot_metadata.delete_metadata"),
            move |s: &mut State, _| delete_metadata(s, path.clone()),
        )
        .danger(),
    );
}

fn delete_metadata(s: &mut State, path: String) {
    let target = path.clone();
    let failed = display("message.screenshot_metadata.delete_failed");
    s.backend.blocking(
        "app__delete_screenshot_metadata",
        move |host| {
            let screenshots = host.screenshots();
            screenshots.ensure_write_allowed(&target).map_err(|error| error.to_string())?;
            screenshots.delete_metadata(&target).then_some(()).ok_or(failed)
        },
        move |s, result: Result<(), String>, _tx| match result {
            Ok(()) => {
                s.ui.toasts.success(display("message.screenshot_metadata.deleted"));
                if s.features.media.detail.path == path {
                    super::detail_load::load(s, &path);
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn confirm_delete(s: &mut State, path: &str) {
    let path = path.to_owned();
    s.ui.confirm = Some(
        Confirm::new(
            display("dialog.screenshot_metadata.delete_file_confirm_title"),
            display("dialog.screenshot_metadata.delete_file_confirm_description"),
            display("common.actions.delete"),
            move |s: &mut State, _| delete_file(s, path.clone()),
        )
        .danger(),
    );
}

fn delete_file(s: &mut State, path: String) {
    s.features.media.detail.deleting = true;
    let target = path.clone();
    s.backend.blocking(
        "app__delete_screenshot_file",
        move |host| host.screenshots().delete_file(&target),
        move |s, result, tx| {
            s.features.media.detail.deleting = false;
            match result {
                Ok(()) => {
                    let viewing = s.features.media.library.mode == Mode::Detail
                        && s.features.media.detail.path == path;
                    let (previous, next) = viewer::neighbors(s);
                    remove(s, std::slice::from_ref(&path));
                    s.ui.toasts.success(display("message.screenshot_metadata.file_deleted"));
                    if viewing {
                        match next.or(previous).filter(|other| *other != path) {
                            Some(other) => viewer::open(s, &other, tx),
                            None => viewer::back(s),
                        }
                    }
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

fn remove(s: &mut State, paths: &[String]) {
    let media = &mut s.features.media;
    load::forget(&mut media.library, &mut media.search.found, paths);
    super::refresh(s);
}

pub fn confirm_delete_many(s: &mut State, paths: Vec<String>) {
    if s.features.media.library.deleting.is_some() || paths.is_empty() {
        return;
    }
    s.ui.confirm = Some(
        Confirm::new(
            super::pictures::counted("dialog.screenshot_metadata.delete_file_confirm_title_bulk", paths.len()),
            display("dialog.screenshot_metadata.delete_file_confirm_description"),
            display("common.actions.delete"),
            move |s: &mut State, _| delete_many(s, paths.clone()),
        )
        .danger(),
    );
}

fn delete_many(s: &mut State, paths: Vec<String>) {
    let cancel = Arc::new(AtomicBool::new(false));
    s.features.media.library.deleting =
        Some(Deleting { done: 0, total: paths.len(), cancel: Arc::clone(&cancel) });
    s.backend.blocking(
        "app__delete_screenshot_files",
        move |host| {
            let (mut deleted, mut failed, mut last) = (Vec::new(), 0usize, String::new());
            for path in &paths {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                match host.screenshots().delete_file(path) {
                    Ok(()) => deleted.push(path.clone()),
                    Err(error) => {
                        failed += 1;
                        last = error.to_string();
                    }
                }
                let done = deleted.len() + failed;
                host.app().update(move |s, _tx| {
                    if let Some(deleting) = &mut s.features.media.library.deleting {
                        deleting.done = done;
                    }
                });
            }
            Ok::<_, String>((deleted, failed, last, cancel.load(Ordering::Relaxed)))
        },
        |s, result, _tx| {
            s.features.media.library.deleting = None;
            let Ok((deleted, failed, last, cancelled)) = result else {
                s.ui.toasts.error(result.err().unwrap_or_default());
                return;
            };
            remove(s, &deleted);
            if !deleted.is_empty() {
                load::load_tree(s);
            }
            let count = deleted.len();
            if cancelled {
                s.ui.toasts.info(super::pictures::counted(
                    "view.tools.gallery_selection.delete_cancelled_toast",
                    count,
                ));
            } else if failed > 0 {
                s.ui.toasts.error(display_with(
                    "view.tools.gallery_selection.delete_partial_toast",
                    &[
                        ("failed", &failed.to_string()),
                        ("succeeded", &count.to_string()),
                        ("reason", &last),
                    ],
                ));
            } else {
                s.ui.toasts
                    .success(super::pictures::counted("view.tools.gallery_selection.deleted_toast", count));
            }
        },
    );
}
