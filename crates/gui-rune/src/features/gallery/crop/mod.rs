//! Cropping a picture before it is uploaded: the one cropper for every page.
//!
//! Call [`open`] with the file, the shape wanted (width over height) and what to
//! do with the PNG. The gallery's own uploads open the same dialog with their
//! extra options.

mod editor;
mod raster;
mod stage;
mod view;

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use rune::{El, Image, ImageCache, Tx};
use rune_kit::Kit;

pub(super) use editor::{Editor, aspect};

use crate::i18n;
use crate::state::State;

pub type Done = Arc<dyn Fn(&mut State, Vec<u8>, &mut Tx) + Send + Sync>;

/// What the crop is for.
#[derive(Clone)]
pub enum Job {
    Upload(crate::gallery::UploadTarget),
    Hand(Done),
}

impl fmt::Debug for Job {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Upload(target) => f.debug_tuple("Upload").field(target).finish(),
            Self::Hand(_) => f.write_str("Hand"),
        }
    }
}

/// Changes the crop, then keeps it inside its limits.
fn change(s: &mut State, change: impl FnOnce(&mut Editor)) {
    if let Some(editor) = s.features.gallery.editor.as_mut() {
        if !editor.sending {
            change(editor);
            editor.clamp();
            if !editor.angle_field.is_focused() {
                editor.angle_field.set_value(Some(editor.crop.angle.into()));
            }
        }
    }
}

/// The picture and its size in pixels. Call off the UI thread.
pub(super) fn decode(bytes: Vec<u8>) -> Result<(Image, [f32; 2]), String> {
    let image = ImageCache::new(Arc::new(|| {})).load(bytes);
    let size = image.wait().map_err(|_| i18n::display("message.file.not_image"))?;
    Ok((image, [size[0] as f32, size[1] as f32]))
}

/// Opens the cropper on a picture file. `done` gets the cropped PNG.
pub fn open(
    s: &mut State,
    path: PathBuf,
    aspect: f32,
    done: impl Fn(&mut State, Vec<u8>, &mut Tx) + Send + Sync + 'static,
) {
    s.features.gallery.tickets += 1;
    let ticket = s.features.gallery.tickets;
    let done: Done = Arc::new(done);
    s.backend.blocking(
        "crop_decode",
        move |_host| {
            let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
            let (image, size) = decode(bytes.clone())?;
            Ok::<_, String>((bytes, image, size))
        },
        move |s, result, _| {
            if s.features.gallery.tickets != ticket {
                return;
            }
            match result {
                Ok((bytes, image, size)) => {
                    let job = Job::Hand(done);
                    let editor = Editor::new(job, aspect, ticket, bytes, image, size);
                    s.features.gallery.editor = Some(editor);
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Mirrors the picture again after a flip toggle.
fn reflip(s: &mut State) {
    let Some(editor) = &s.features.gallery.editor else { return };
    let (image, size, crop, ticket) =
        (editor.original.clone(), editor.size, editor.crop, editor.ticket);
    s.backend.blocking(
        "app__flip_upload_image",
        move |_host| raster::flipped(image, size, crop.flip_h, crop.flip_v),
        move |s, result: Result<Image, String>, _tx| {
            let Some(editor) = &mut s.features.gallery.editor else { return };
            if editor.ticket != ticket
                || (editor.crop.flip_h, editor.crop.flip_v) != (crop.flip_h, crop.flip_v)
            {
                return;
            }
            match result {
                Ok(image) => editor.shown = image,
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// What is in the frame, as a PNG. Call off the UI thread.
pub(super) fn png(editor: &Editor) -> Result<Vec<u8>, String> {
    let (size, aspect) = (editor.size, editor.aspect);
    let out = editor.crop.output(size, aspect);
    let frame = editor.crop.frame(size, aspect);
    let image =
        raster::flipped(editor.original.clone(), size, editor.crop.flip_h, editor.crop.flip_v)?;
    let pixels = raster::render(image, size, frame, out, editor.crop)?;
    let name = format!("vrcx-0-crop-{}-{}.png", std::process::id(), editor.ticket);
    let path = std::env::temp_dir().join(name);
    let written = rune::render::write_png(&path, out[0], out[1], &pixels)
        .and_then(|()| std::fs::read(&path));
    let _ = std::fs::remove_file(&path);
    written.map_err(|error| error.to_string())
}

/// Closes the dialog and hands the PNG on.
fn hand(s: &mut State) {
    let Some(editor) = s.features.gallery.editor.take() else { return };
    let Job::Hand(done) = editor.job.clone() else { return };
    s.backend.blocking(
        "crop_encode",
        move |_host| png(&editor),
        move |s, result: Result<Vec<u8>, String>, tx| match result {
            Ok(png) => done(s, png, tx),
            Err(error) => {
                let title = i18n::display("message.image.label.crop_image");
                s.ui.toasts.error(i18n::labelled(&title, &error));
            }
        },
    );
}

/// The dialog for one of the gallery's uploads.
pub(super) fn upload_overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if s.features.gallery.editor.as_ref().is_some_and(|e| matches!(e.job, Job::Upload(_))) {
        view::overlay(s, k, layer);
    }
}

/// The dialog another page asked for. The world page draws it, so that it lies
/// over the dialogs it was opened from.
pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if s.features.gallery.editor.as_ref().is_some_and(|e| matches!(e.job, Job::Hand(_))) {
        view::overlay(s, k, layer);
    }
}

/// The dialog on a made-up picture, for demo scenes and tests.
pub fn sample(s: &mut State) {
    let image = crate::features::media::picture(9, 960, 540);
    let done: Done = Arc::new(|_, _, _| {});
    let editor = Editor::new(Job::Hand(done), 4.0 / 3.0, 1, Vec::new(), image, [960.0, 540.0]);
    s.features.gallery.editor = Some(editor);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_callers_get_a_png_of_the_shape_they_asked_for() {
        let mut s = State::default();
        sample(&mut s);
        let editor = s.features.gallery.editor.as_ref().unwrap();
        let Ok(png) = png(editor) else { return };
        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!(decode(png).unwrap().1, [720.0, 540.0]);
    }

    #[test]
    fn uploading_closes_the_dialog_and_encodes() {
        let mut s = State::default();
        sample(&mut s);
        hand(&mut s);
        assert!(s.features.gallery.editor.is_none());
    }
}
