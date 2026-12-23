//! Replacing an avatar's picture with a file from this computer.

use std::path::{Path, PathBuf};

use rune::{FileDialogOptions, Tx};
use serde_json::Value;
use vrcx_0_application::media::{LegacyEntityImageKind, LegacyEntityImageUploadInput};

use super::actions::{answer, change};
use crate::i18n;
use crate::state::State;

/// VRChat's limit on an uploaded picture.
const MAX_BYTES: u64 = 20_000_000;

fn subject(s: &State, id: &str) -> Option<super::Row> {
    super::row(s, id).cloned().or_else(|| crate::features::avatarview::row(s, id))
}

/// Asks for a file and crops it, then uploads.
pub fn pick(s: &mut State, id: &str, tx: &mut Tx) {
    s.ui.open = None;
    let Some(row) = subject(s, id) else {
        return;
    };
    let owner = s.store.me().to_owned();
    let options = FileDialogOptions {
        title: i18n::display("view.my_avatars.action.change_avatar_image"),
        ..FileDialogOptions::default()
    }
    .filter(&crate::i18n::t("ui.shell.filter_images", "Images"), &["png", "jpg", "jpeg", "gif", "webp"]);
    crate::features::desktop::pick_file(tx, options, move |s: &mut State, path, _| {
        if let Some(path) = path.filter(|_| s.store.me() == owner) {
            crop(s, row, path);
        }
    });
}

/// Checks the file, then has it cut to 4:3, the shape VRChat shows.
fn crop(s: &mut State, row: super::Row, path: PathBuf) {
    let owner = s.store.me().to_owned();
    s.backend.blocking(
        "read_avatar_picture",
        move |_| read(&path).map(|_| path),
        move |s, checked, _| match checked {
            Ok(path) if s.store.me() == owner => cut(s, row, path),
            Ok(_) => {}
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn cut(s: &mut State, row: super::Row, path: PathBuf) {
    let current = if row.image_url.is_empty() {
        row.thumbnail_url
    } else {
        row.image_url
    };
    let owner = s.store.me().to_owned();
    crate::features::worldview::crop::open(s, path, 4.0 / 3.0, move |s, png, _| {
        if s.store.me() == owner {
            upload(s, &row.id, current.clone(), png);
        }
    });
}

#[must_use]
pub fn is_raster(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"GIF8")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}

/// The file as base64, refused when it is too large or not a picture.
pub fn read(path: &Path) -> Result<String, String> {
    let size = std::fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size >= MAX_BYTES {
        return Err(i18n::display("view.my_avatars.error.selected_image_is_too_large"));
    }
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    if !is_raster(&bytes) {
        return Err(i18n::display("view.my_avatars.error.selected_file_is_not_an_image"));
    }
    Ok(base64(&bytes))
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let byte = |at: usize| chunk.get(at).copied().map_or(0, u32::from);
        let value = (byte(0) << 16) | (byte(1) << 8) | byte(2);
        for at in 0..4 {
            if at <= chunk.len() {
                out.push(char::from(TABLE[((value >> (18 - 6 * at)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn upload(s: &mut State, id: &str, current: String, png: Vec<u8>) {
    let entity_id = id.to_owned();
    s.ui.toasts.info(i18n::t("ui.avatars.uploading", "Uploading the picture…"));
    change(
        s,
        id,
        "app__vrchat_media_avatar_image_upload_legacy",
        "view.my_avatars.toast.failed_to_upload_avatar_image",
        move |host| async move {
            let fitted = host
                .media()
                .resize_image_to_fit_limits(&base64(&png))
                .map_err(|error| error.to_string())?;
            let input = LegacyEntityImageUploadInput {
                entity_id,
                image_url: current,
                base64_file: fitted,
                file_size_in_bytes: None,
            };
            let response = host
                .media()
                .upload_legacy_entity_image(
                    input,
                    LegacyEntityImageKind::Avatar,
                    "app__vrchat_media_avatar_image_upload_legacy",
                )
                .await
                .map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        |s, json: Value| {
            super::changed(s, &json["avatar"]);
            crate::features::avatarview::refresh(s);
            s.ui.toasts.success(i18n::display("view.my_avatars.success.avatar_image_updated"));
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_recognised_and_encoded() {
        assert!(is_raster(b"GIF89a"));
        assert!(!is_raster(b"<svg/>"));
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(b"fo"), "Zm8=");
    }
}
