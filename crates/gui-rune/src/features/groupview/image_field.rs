//! Choosing a picture from the user's VRChat gallery, by id or by sight.

use rune::{El, SurfaceFit, TextEdit, el, row};
use rune_kit::{ButtonVariant, Kit, Spinner};
use serde_json::{Value, json};

use super::model::{file_url, list, str_of};
use super::widgets::{button, caption, form, input, note, problem};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct Picker {
    pub id: TextEdit,
    pub load: Load,
    pub files: Vec<Value>,
    /// The banner a profile is being given, and its icon.
    pub icons: Vec<Value>,
}

/// Starts a field holding `image_id` and lists the gallery.
pub fn open(s: &mut State, image_id: &str) {
    s.features.groupview.forms.images = Picker { id: TextEdit::new(image_id.to_owned()), ..Picker::default() };
    refresh(s);
}

pub fn refresh(s: &mut State) {
    s.features.groupview.forms.images.load = Load::Loading;
    files(s, "gallery", |s, result| {
        let picker = &mut s.features.groupview.forms.images;
        match result {
            Ok(files) => {
                picker.files = files;
                picker.load = Load::Ready;
            }
            Err(error) => picker.load = Load::Failed(error),
        }
    });
}

/// The user's files under `tag`, newest first.
pub fn files(s: &mut State, tag: &'static str, land: fn(&mut State, Result<Vec<Value>, String>)) {
    s.backend.call(
        "app__vrchat_media_files_get",
        move |host| async move {
            let params = serde_json::from_value(json!({ "n": 100, "tag": tag })).map_err(|e| e.to_string())?;
            super::api::unwrap(host.vrchat_remote().media_files(params).await)
        },
        move |s, result: Result<Value, String>, _| {
            let result = result.map(|body| {
                let mut files = list(body, "files");
                files.reverse();
                files
            });
            land(s, result);
        },
    );
}

/// A grid of the files; `current` is outlined and `pick` gets the pressed id.
pub fn grid(
    s: &State,
    k: &Kit,
    key: &str,
    files: &[Value],
    current: &str,
    pick: fn(&mut State, &str),
) -> El {
    let mut grid = row().w_full().gap(6.0).flex_wrap();
    for file in files {
        let id = str_of(file, "id").to_owned();
        if id.is_empty() {
            continue;
        }
        let name = if str_of(file, "name").is_empty() { id.clone() } else { str_of(file, "name").to_owned() };
        let chosen = id == current;
        let mut tile = el().key(format!("{key}-{id}")).role("button").label(name).size(72.0, 72.0).radius(8.0);
        tile = match s.ui.images.get(&s.backend, file_url(file), 200.0) {
            Some(pixels) => tile.pixels_fit(&pixels, SurfaceFit::Fill),
            None => tile.fill(k.c.surface_raised),
        };
        if chosen {
            tile = tile.border(2.0, k.c.border_strong);
        }
        grid = grid.child(tile.on_press_tx(move |s: &mut State, _| pick(s, &id)));
    }
    grid
}

pub fn view(s: &State, k: &Kit) -> El {
    let picker = &s.features.groupview.forms.images;
    let label = i18n::display("dialog.group.label.gallery_image_id");
    let bar = row()
        .w_full()
        .gap(6.0)
        .child(button(k, "image-clear", &i18n::display("common.actions.clear"), ButtonVariant::Neutral, |s, _| {
            s.features.groupview.forms.images.id = TextEdit::default();
        }))
        .child(button(k, "image-refresh", &i18n::display("common.actions.refresh"), ButtonVariant::Neutral, |s, _| {
            refresh(s);
        }));
    let mut body = form("image-field")
        .child(input(k, "image-id", &label, &picker.id, |s| &mut s.features.groupview.forms.images.id))
        .child(bar);
    match &picker.load {
        Load::Loading => body = body.child(Spinner::new().build(k)),
        Load::Failed(error) => body = body.child(problem(k, error)),
        _ if picker.files.is_empty() => {
            body = body.child(caption(k, &i18n::display("dialog.group.empty.no_gallery_images")));
            body = body.child(note(k, &i18n::display("dialog.group.action.refresh_to_load_gallery_images")));
        }
        _ => {
            body = body.child(grid(s, k, "image", &picker.files, picker.id.text.trim(), |s, id| {
                s.features.groupview.forms.images.id = TextEdit::new(id.to_owned());
            }));
        }
    }
    body
}
