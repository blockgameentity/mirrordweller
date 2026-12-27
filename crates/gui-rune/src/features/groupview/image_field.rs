//! Choosing a picture from the user's VRChat gallery, by id or by sight.

use rune::{El, SurfaceFit, TextEdit, col, el, row, spacer};
use rune_kit::{Kit, Spinner, TextInput};
use serde_json::{Value, json};

use super::model::{file_url, list, str_of};
use super::widgets::{caption, note, problem};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

#[derive(Debug, Clone, Default)]
pub struct Picker {
    pub id: TextEdit,
    pub load: Load,
    pub files: Vec<Value>,
    /// The user's icons, once they are here. Only a profile takes one.
    pub icons: Option<Vec<Value>>,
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

/// Where the pictures will be, as tall as one row of them.
pub fn waiting(k: &Kit) -> El {
    el().w_full().h(72.0).center().child(Spinner::new().build(k))
}

/// The gallery to choose from, and a box for the id of a picture that is not in it.
pub fn view(s: &State, k: &Kit) -> El {
    let picker = &s.features.groupview.forms.images;
    let chosen = picker.id.text.trim();
    let pictures = match &picker.load {
        Load::Idle | Load::Loading => waiting(k),
        Load::Failed(error) => problem(k, error),
        Load::Ready if picker.files.is_empty() => note(k, &i18n::display("dialog.group.empty.no_gallery_images")),
        // Pressing the chosen picture again takes it out.
        Load::Ready => grid(s, k, "image", &picker.files, chosen, |s, id| {
            let field = &mut s.features.groupview.forms.images.id;
            *field = if field.text.trim() == id { TextEdit::default() } else { TextEdit::new(id.to_owned()) };
        }),
    };
    let head = row()
        .w_full()
        .items_center()
        .child(caption(k, &i18n::t("ui.groupview.picture", "Picture")))
        .child(spacer())
        .child(crate::ui::refresh_button(k, "image-refresh", picker.load == Load::Loading, |s, _| refresh(s)));
    let label = i18n::display("dialog.group.label.gallery_image_id");
    let mut field = row().w_full().gap(4.0).items_center().child(
        TextInput::new(&picker.id)
            .label(label.clone())
            .placeholder(label)
            .on_edit(|s: &mut State| &mut s.features.groupview.forms.images.id)
            .build(k)
            .key("image-id")
            .grow(1.0)
            .w(0.0),
    );
    if !chosen.is_empty() {
        field = field.child(crate::ui::icon_button(k, "image-clear", &icons::X, &i18n::display("common.actions.clear"), false, |s, _| {
            s.features.groupview.forms.images.id = TextEdit::default();
        }));
    }
    col().key("image-field").w_full().gap(6.0).child(head).child(pictures).child(field)
}
