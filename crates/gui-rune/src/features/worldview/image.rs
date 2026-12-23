//! Replacing the world's picture with a file from this computer.

use std::io::Read;
use std::path::PathBuf;


use rune::{FileDialogOptions, Tx};
use vrcx_0_application::media::{LegacyEntityImageKind, LegacyEntityImageUploadInput};

use super::model::{World, answer};
use crate::i18n;
use crate::state::State;

/// VRChat's limit on an uploaded picture.
const MAX_BYTES: u64 = 20_000_000;

pub fn pick(s: &mut State, tx: &mut Tx) {
    let generation = s.features.worldview.generation;
    let options = FileDialogOptions {
        title: i18n::display("dialog.world.action.change_world_image"),
        ..FileDialogOptions::default()
    }
    .filter(&crate::i18n::t("ui.shell.filter_images", "Images"), &["png", "jpg", "jpeg", "gif", "webp"]);
    tx.pick_file(options, move |s: &mut State, result, _| match result {
        Ok(Some(file)) => {
            if let Some(path) = file.path().filter(|_| s.features.worldview.is(generation)) {
                crop(s, path.to_path_buf());
            }
        }
        Ok(None) => {}
        Err(_) => s.ui.toasts.error(i18n::display("dialog.world.toast.failed_to_upload_world_image")),
    });
}

/// Checks the file, then has it cut to the shape of a world picture.
fn crop(s: &mut State, path: PathBuf) {
    let generation = s.features.worldview.generation;
    s.backend.blocking(
        "read_world_picture",
        move |_| check(&path).map(|()| path),
        move |s, checked, _| match checked {
            Ok(path) if s.features.worldview.is(generation) => cut(s, path),
            Ok(_) => {}
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn cut(s: &mut State, path: PathBuf) {
    let generation = s.features.worldview.generation;
    super::crop::open(s, path, 4.0 / 3.0, move |s, png, _| {
        if s.features.worldview.is(generation) {
            upload(s, png);
        }
    });
}

fn is_raster(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"GIF8")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}

fn check(path: &std::path::Path) -> Result<(), String> {
    let size = std::fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size >= MAX_BYTES {
        return Err(i18n::display("dialog.world.error.selected_image_is_too_large"));
    }
    let mut start = [0; 12];
    let read = std::fs::File::open(path).and_then(|mut file| file.read_exact(&mut start));
    if read.is_err() || !is_raster(&start) {
        return Err(i18n::display("dialog.world.error.selected_file_is_not_an_image"));
    }
    Ok(())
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

fn upload(s: &mut State, png: Vec<u8>) {

    let wv = &s.features.worldview;
    let Some(world) = wv.world.as_ref() else {
        return;
    };
    let generation = wv.generation;
    let id = world.id.clone();
    let current =
        if world.image_url.is_empty() { world.thumbnail_url.clone() } else { world.image_url.clone() };
    s.ui.toasts.info(i18n::t("ui.worldview.uploading", "Uploading the picture…"));
    s.backend.call(
        "app__vrchat_media_world_image_upload_legacy",
        move |host| async move {
            let encoded = base64(&png);

            let fitted = host.media().resize_image_to_fit_limits(&encoded).map_err(|e| e.to_string())?;
            let input = LegacyEntityImageUploadInput {
                entity_id: id,
                image_url: current,
                base64_file: fitted,
                file_size_in_bytes: None,
            };
            let response = host
                .media()
                .upload_legacy_entity_image(
                    input,
                    LegacyEntityImageKind::World,
                    "app__vrchat_media_world_image_upload_legacy",
                )
                .await
                .map_err(|e| e.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, result: Result<serde_json::Value, String>, _| match result {
            Ok(json) => {
                s.ui.toasts.success(i18n::display("dialog.world.success.world_image_updated"));
                if s.features.worldview.is(generation) {
                    if let Some(world) = World::parse(json["world"].clone()) {
                        s.features.worldview.world = Some(world);
                    }
                    super::load::refresh(s);
                }
            }
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("dialog.world.toast.failed_to_upload_world_image")
            )),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_encoded_with_padding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
