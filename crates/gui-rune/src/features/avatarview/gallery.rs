//! The avatar's gallery: reading it, and the owner's changes to it.

use rune::{FileDialogOptions, Tx};
use serde_json::Value;

use super::model::field;
use crate::features::avatars::{answer, read_picture};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::Confirm;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Image {
    pub file_id: String,
    pub url: String,
    order: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Gallery {
    pub load: Load,
    pub images: Vec<Image>,
    pub at: usize,
    /// An upload, move or delete is on its way.
    pub busy: bool,
}

impl Image {
    /// One with no address, so the demo draws its frame.
    pub fn sample(file_id: &str) -> Self {
        Self {
            file_id: file_id.to_owned(),
            ..Self::default()
        }
    }
}

#[must_use]
pub fn parse(json: &Value) -> Vec<Image> {
    let rows = json.as_array().or_else(|| json.get("files").and_then(Value::as_array));
    let mut images: Vec<Image> = rows
        .into_iter()
        .flatten()
        .map(|row| {
            let latest = row
                .get("versions")
                .and_then(Value::as_array)
                .and_then(|versions| versions.last())
                .and_then(|version| version.get("file"))
                .map_or("", |file| field(file, "url"));
            let url = [latest, field(row, "url"), field(row, "fileUrl"), field(row, "imageUrl")]
                .into_iter()
                .find(|url| !url.is_empty())
                .unwrap_or_default();
            Image {
                file_id: field(row, "id").to_owned(),
                url: url.to_owned(),
                order: row.get("order").and_then(Value::as_i64).unwrap_or(i64::MAX),
            }
        })
        .collect();
    images.sort_by_key(|image| image.order);
    images
}

pub fn ensure(s: &mut State) {
    if matches!(s.features.avatarview.gallery.load, Load::Idle | Load::Failed(_)) {
        load(s);
    }
}

pub fn load(s: &mut State) {
    let view = &mut s.features.avatarview;
    let (id, generation) = (view.id.clone(), view.generation);
    view.gallery.load = Load::Loading;
    s.backend.call(
        "app__vrchat_avatar_gallery_get",
        move |host| async move {
            let response = host
                .vrchat_remote()
                .avatar_gallery(id)
                .await
                .map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, result: Result<Value, String>, _| {
            if !s.features.avatarview.is(generation) {
                return;
            }
            let gallery = &mut s.features.avatarview.gallery;
            match result {
                Ok(json) => {
                    gallery.images = parse(&json);
                    gallery.at = gallery.at.min(gallery.images.len().saturating_sub(1));
                    gallery.load = Load::Ready;
                }
                Err(error) => gallery.load = Load::Failed(error),
            }
        },
    );
}

/// Ends a change: says what went wrong, and reads the gallery again.
fn finished(s: &mut State, generation: u64, result: Result<Value, String>, failed: &str, done: Option<&str>) {
    match result {
        Ok(_) => {
            if let Some(done) = done {
                s.ui.toasts.success(i18n::display(done));
            }
        }
        Err(error) => s
            .ui
            .toasts
            .error(format!("{}: {error}", i18n::display(failed))),
    }
    if s.features.avatarview.is(generation) {
        s.features.avatarview.gallery.busy = false;
        load(s);
    }
}

pub fn upload(s: &mut State, tx: &mut Tx) {
    let view = &s.features.avatarview;
    let (id, generation) = (view.id.clone(), view.generation);
    let options = FileDialogOptions {
        title: i18n::display("dialog.screenshot_metadata.upload"),
        ..FileDialogOptions::default()
    }
    .filter(&crate::i18n::t("ui.shell.filter_images", "Images"), &["png", "jpg", "jpeg", "gif", "webp"]);
    crate::features::desktop::pick_file(tx, options, move |s: &mut State, path, _| {
        let Some(path) = path.filter(|_| s.features.avatarview.is(generation)) else {
            return;
        };
        s.features.avatarview.gallery.busy = true;
        s.backend.call(
            "app__vrchat_media_avatar_gallery_image_upload",
            move |host| async move {
                let fitted = host
                    .media()
                    .resize_image_to_fit_limits(&read_picture(&path)?)
                    .map_err(|error| error.to_string())?;
                let response = host
                    .vrchat_remote()
                    .upload_avatar_gallery_image(fitted, id)
                    .await
                    .map_err(|error| error.to_string())?;
                answer(response.status, &response.data)
            },
            move |s, result, _| {
                finished(
                    s,
                    generation,
                    result,
                    "dialog.avatar.toast.failed_to_upload_avatar_gallery_image",
                    Some("dialog.avatar.label.avatar_gallery_image_uploaded"),
                );
            },
        );
    });
}

/// Swaps the shown image with its neighbour.
pub fn shift(s: &mut State, later: bool) {
    let view = &mut s.features.avatarview;
    let (id, generation) = (view.id.clone(), view.generation);
    let gallery = &mut view.gallery;
    let to = if later {
        gallery.at + 1
    } else {
        gallery.at.wrapping_sub(1)
    };
    if to >= gallery.images.len() || gallery.at >= gallery.images.len() {
        return;
    }
    gallery.images.swap(gallery.at, to);
    gallery.at = to;
    gallery.busy = true;
    let ids: Vec<String> = gallery.images.iter().map(|it| it.file_id.clone()).collect();
    s.backend.call(
        "app__vrchat_avatar_gallery_order_set",
        move |host| async move {
            let response = host
                .vrchat_remote()
                .set_avatar_gallery_order(id, ids)
                .await
                .map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, result, _| {
            finished(
                s,
                generation,
                result,
                "dialog.avatar.toast.failed_to_reorder_avatar_gallery",
                None,
            );
        },
    );
}

pub fn ask_delete(s: &mut State, file_id: &str) {
    let file_id = file_id.to_owned();
    let confirm = Confirm::new(
        i18n::display("dialog.avatar.modal.delete_gallery_image"),
        String::new(),
        i18n::display("common.actions.delete"),
        move |s, _| delete(s, file_id.clone()),
    );
    s.ui.confirm = Some(confirm.danger());
}

fn delete(s: &mut State, file_id: String) {
    let generation = s.features.avatarview.generation;
    s.features.avatarview.gallery.busy = true;
    s.backend.call(
        "app__vrchat_media_file_delete",
        move |host| async move {
            let response = host
                .vrchat_remote()
                .delete_media_file(file_id)
                .await
                .map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, result, _| {
            finished(
                s,
                generation,
                result,
                "dialog.avatar.toast.failed_to_delete_avatar_gallery_image",
                Some("dialog.avatar.label.avatar_gallery_image_deleted"),
            );
        },
    );
}
