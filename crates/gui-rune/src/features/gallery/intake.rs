//! Getting a picture in (picked, dropped or pasted), checking it and sending
//! the result.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rune::{Image, Tx};
use serde_json::{Value, json};

use super::crop::{self, Editor, Job};
use super::load::{self, body, input};
use super::state::Place;
use super::{emoji, model};
use crate::backend::Host;
use crate::gallery::{Tab, UploadTarget, build_print_upload_params, can_upload_target};
use crate::i18n;
use crate::state::State;

const MAX_BYTES: usize = 20_000_000;
const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];

/// Where a picture dropped on `place` would go.
pub fn target(place: Place) -> Option<UploadTarget> {
    match place {
        Place::Files(Tab::Gallery) => Some(UploadTarget::Gallery),
        Place::Files(Tab::Icons) => Some(UploadTarget::Icons),
        Place::Files(Tab::Prints) => Some(UploadTarget::Prints),
        Place::Stock(..) => match place.stock_tab()?.upload_target? {
            "emojis" => Some(UploadTarget::Emojis),
            "stickers" => Some(UploadTarget::Stickers),
            _ => None,
        },
    }
}

fn place_of(target: UploadTarget) -> Place {
    match target {
        UploadTarget::Gallery => Place::Files(Tab::Gallery),
        UploadTarget::Icons => Place::Files(Tab::Icons),
        UploadTarget::Prints => Place::Files(Tab::Prints),
        UploadTarget::Emojis => Place::Stock("emojis", "custom"),
        UploadTarget::Stickers => Place::Stock("stickers", "custom"),
    }
}

pub fn allowed(s: &mut State, target: UploadTarget) -> bool {
    let allowed = can_upload_target(target, super::state::is_vrc_plus(s));
    if !allowed {
        s.ui.toasts.error(i18n::display("message.vrcplus.required"));
    }
    allowed
}

/// The kind of picture these bytes are, as a file extension.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        [b'B', b'M', ..] => Some("bmp"),
        _ => None,
    }
}

pub fn choose(s: &mut State, target: UploadTarget, tx: &mut Tx) {
    if !allowed(s, target) {
        return;
    }
    let options = crate::features::desktop::dialog_options("", None, &[(&crate::i18n::t("ui.shell.filter_images", "Images"), EXTENSIONS)]);
    crate::features::desktop::pick_file(tx, options, move |s: &mut State, path, _tx| {
        if let Some(path) = path {
            take_file(s, target, path);
        }
    });
}

pub fn dropped(s: &mut State, place: Place, files: &[PathBuf]) {
    let (Some(target), Some(path)) = (target(place), files.first()) else { return };
    if allowed(s, target) {
        take_file(s, target, path.clone());
    }
}

fn take_file(s: &mut State, target: UploadTarget, path: PathBuf) {
    open(s, target, move || {
        let size = std::fs::metadata(&path).map_err(|error| error.to_string())?.len();
        if size >= MAX_BYTES as u64 {
            return Err(i18n::display("message.file.too_large"));
        }
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("").to_owned();
        std::fs::read(&path).map(|bytes| (name, bytes)).map_err(|error| error.to_string())
    });
}

pub fn paste(s: &mut State, target: UploadTarget) {
    if !allowed(s, target) {
        return;
    }
    open(s, target, || {
        let image = vrcx_0_host_desktop::clipboard::read_clipboard_image()
            .map_err(|error| error.to_string())?
            .ok_or_else(|| i18n::display("message.file.clipboard_no_image"))?;
        let bytes = vrcx_0_media::media_files::decode_file_base64(&image.data_base64)
            .map_err(|error| error.to_string())?;
        Ok((image.file_name, bytes))
    });
}

/// Reads and decodes off the UI thread, then shows the editor.
fn open(
    s: &mut State,
    target: UploadTarget,
    read: impl FnOnce() -> Result<(String, Vec<u8>), String> + Send + 'static,
) {
    s.features.gallery.tickets += 1;
    let ticket = s.features.gallery.tickets;
    s.backend.blocking(
        "app__read_upload_image",
        move |_host| {
            let (name, bytes) = read()?;
            if bytes.len() >= MAX_BYTES {
                return Err(i18n::display("message.file.too_large"));
            }
            if sniff(&bytes).is_none() {
                return Err(i18n::display("message.file.not_image"));
            }
            let (image, size) = crop::decode(bytes.clone())?;
            Ok((name, bytes, image, size))
        },
        move |s, result: Result<(String, Vec<u8>, Image, [f32; 2]), String>, _tx| {
            if s.features.gallery.tickets != ticket {
                return;
            }
            match result {
                Ok((name, bytes, image, size)) => {
                    show(s, target, &name, bytes, image, size);
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Opens the editor on a decoded picture.
pub fn show(
    s: &mut State,
    target: UploadTarget,
    name: &str,
    bytes: Vec<u8>,
    image: Image,
    size: [f32; 2],
) {
    let gallery = &mut s.features.gallery;
    if target == UploadTarget::Emojis {
        gallery.emoji = emoji::from_name(name, &gallery.emoji);
    }
    let (job, shape) = (Job::Upload(target), crop::aspect(target));
    gallery.editor = Some(Editor::new(job, shape, gallery.tickets, bytes, image, size));
}

/// The picture to send as base64: the file itself, or the crop as a PNG.
fn encode(editor: &Editor) -> Result<String, String> {
    let untouched = editor.crop.untouched(editor.size, editor.aspect);
    let extension = if untouched { sniff(&editor.source).unwrap_or("png") } else { "png" };
    let path = std::env::temp_dir().join(format!(
        "vrcx-0-upload-{}-{}.{extension}",
        std::process::id(),
        editor.ticket
    ));
    let cut;
    let bytes = if untouched {
        editor.source.as_slice()
    } else {
        cut = crop::png(editor)?;
        cut.as_slice()
    };
    let encoded = std::fs::write(&path, bytes).map_err(|error| error.to_string()).and_then(|()| {
        vrcx_0_host_desktop::shell_actions::file_base64(path_str(&path)?)
            .map_err(|error| error.to_string())
    });
    let _ = std::fs::remove_file(&path);
    encoded
}

fn path_str(path: &Path) -> Result<&str, String> {
    path.to_str().ok_or_else(|| "the temporary folder has an unreadable name".to_owned())
}

struct Request {
    target: UploadTarget,
    emoji: Value,
    note: String,
    crop_border: bool,
}

async fn upload(host: &Host, request: Request, data: String) -> Result<Value, String> {
    let remote = host.vrchat_remote();
    match request.target {
        UploadTarget::Gallery => body(remote.upload_gallery_image(data).await),
        UploadTarget::Icons => body(remote.upload_vrc_plus_icon(data).await),
        UploadTarget::Stickers => body(remote.upload_sticker(data).await),
        UploadTarget::Emojis => body(remote.upload_emoji(data, input(request.emoji)?).await),
        UploadTarget::Prints => {
            let stamp = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
            let (note, timestamp) = build_print_upload_params(Some(&request.note), &stamp);
            let params = input(json!({"note": note, "timestamp": timestamp}))?;
            body(remote.upload_print(data, request.crop_border, params).await)
        }
    }
}

pub fn send(s: &mut State) {
    let gallery = &mut s.features.gallery;
    let Some(editor) = gallery.editor.as_mut() else { return };
    if editor.sending {
        return;
    }
    let Job::Upload(target) = editor.job else { return };
    let request = Request {
        target,
        emoji: emoji::params(&gallery.emoji),
        note: editor.note.text.clone(),
        crop_border: editor.crop_border,
    };
    if !allowed(s, request.target) {
        return;
    }
    let Some(editor) = s.features.gallery.editor.as_mut() else { return };
    editor.sending = true;
    let work = editor.clone();
    let place = place_of(request.target);
    s.features.gallery.uploading = Some(place.key());
    s.backend.call(
        "app__vrchat_media_image_upload",
        move |host| async move {
            let data = tokio::task::spawn_blocking(move || encode(&work))
                .await
                .map_err(|error| error.to_string())??;
            tokio::time::timeout(Duration::from_secs(30), upload(&host, request, data))
                .await
                .map_err(|_| "Upload timed out".to_owned())?
        },
        move |s, result: Result<Value, String>, _tx| {
            s.features.gallery.uploading = None;
            match result {
                Ok(answer) => {
                    s.features.gallery.editor = None;
                    s.ui.toasts.success(i18n::display("message.upload.success"));
                    landed(s, place, target, &answer);
                }
                Err(error) => {
                    if let Some(editor) = &mut s.features.gallery.editor {
                        editor.sending = false;
                    }
                    let title = i18n::display("message.upload.error");
                    s.ui.toasts.error(i18n::labelled(&title, &error));
                }
            }
        },
    );
}

/// Shows the new picture first, or reads the list again.
fn landed(s: &mut State, place: Place, target: UploadTarget, answer: &Value) {
    if model::text_at(answer, "/id").is_empty() {
        return load::list(s, place);
    }
    let item = if target == UploadTarget::Prints {
        model::print_item(answer)
    } else {
        model::file_item(answer)
    };
    let key = place.key();
    if let Some(shelf) = s.features.gallery.shelves.get_mut(&key) {
        Arc::make_mut(&mut shelf.items).insert(0, item);
        shelf.version += 1;
    }
}
