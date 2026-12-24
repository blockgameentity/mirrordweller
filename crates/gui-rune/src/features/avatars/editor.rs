//! The one open editing dialog: local tags, details or content tags. The page
//! and the avatar panel open the same ones.

use rune::{El, TextEdit, Tx, row, spacer};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Spinner};

use super::model::Row;
use super::{content, details, tags};
use crate::i18n;
use crate::state::State;

#[derive(Debug, Clone)]
pub enum Editor {
    Tags(tags::Form),
    Details(details::Form),
    Content(content::Form),
}

/// What is typed into the open dialog.
#[derive(Debug, Clone, Default)]
pub struct Fields {
    pub tag: TextEdit,
    pub name: TextEdit,
    pub description: TextEdit,
    pub author_tags: TextEdit,
    pub content_tags: TextEdit,
}

/// The avatar `id` as the page or the panel last read it.
fn subject(s: &State, id: &str) -> Option<Row> {
    super::row(s, id).cloned().or_else(|| crate::features::avatarview::row(s, id))
}

fn open(s: &mut State, editor: Editor) {
    s.ui.open = None;
    s.features.avatars.editor = Some(editor);
    s.features.avatars.editor_generation += 1;
    s.features.avatars.saving = false;
}

pub fn manage_tags(s: &mut State, id: &str) {
    let Some(row) = subject(s, id) else {
        return;
    };
    s.features.avatars.fields = Fields::default();
    open(s, Editor::Tags(tags::Form::new(id, &row.name, row.tags)));
}

pub fn edit_details(s: &mut State, id: &str) {
    let Some(row) = subject(s, id) else {
        return;
    };
    let (form, fields) = details::Form::new(&row);
    s.features.avatars.fields = fields;
    open(s, Editor::Details(form));
    details::load_styles(s);
}

pub fn edit_content_tags(s: &mut State, id: &str) {
    let Some(row) = subject(s, id) else {
        return;
    };
    let (form, fields) = content::Form::new(row);
    s.features.avatars.fields = fields;
    open(s, Editor::Content(form));
    content::load_own(s);
}

pub fn saving(s: &mut State, on: bool) {
    s.features.avatars.saving = on;
}

/// Closes the dialog a save came from, unless another has opened since.
pub fn done(s: &mut State, generation: u64) {
    if s.features.avatars.editor_generation == generation {
        s.features.avatars.editor = None;
    }
}

fn close(s: &mut State) {
    if !s.features.avatars.saving {
        s.features.avatars.editor = None;
        s.ui.open = None;
    }
}

/// Cancel and Save.
pub fn buttons(k: &Kit, saving: bool, blocked: bool, save: fn(&mut State)) -> El {
    let mut line = row().w_full().gap(8.0).items_center().child(spacer());
    if saving {
        line = line.child(Spinner::new().build(k));
    }
    line.child(
        Button::new(i18n::display("common.actions.cancel"))
            .variant(ButtonVariant::Neutral)
            .disabled(saving)
            .on_press(close)
            .build(k)
            .key("avatar-editor-cancel"),
    )
    .child(
        Button::new(i18n::display("common.actions.save"))
            .variant(ButtonVariant::Contrast)
            .disabled(saving || blocked)
            .on_press_tx(move |s: &mut State, _: &mut Tx| save(s))
            .build(k)
            .key("avatar-editor-save"),
    )
}

pub fn show(
    k: &Kit,
    layer: &mut Vec<El>,
    key: &str,
    title: String,
    description: Option<String>,
    width: f32,
    body: El,
) {
    let mut dialog = Dialog::new(key.to_owned(), title).open(true).width(width).fit().child(body);
    if let Some(description) = description {
        dialog = dialog.description(description);
    }
    dialog.on_close(close).build(k, layer);
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let slice = &s.features.avatars;
    let Some(editor) = &slice.editor else {
        return;
    };
    match editor {
        Editor::Tags(form) => tags::dialog(k, layer, slice.saving, &slice.fields.tag, form),
        Editor::Details(form) => details::dialog(s, k, layer, form),
        Editor::Content(form) => content::dialog(s, k, layer, form),
    }
}
