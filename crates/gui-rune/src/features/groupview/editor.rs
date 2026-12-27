//! Which of this feature's dialogs is open, and the small ones.

use rune::{El, SurfaceFit, TextEdit, col, el};
use rune_kit::{Dialog, Kit};

use super::widgets::{footer, form, input};
use super::{actions, event_form, event_form_view, gallery, gallery_view, image_field, menu};
use super::{post_form, profile_form, roles_view, instance_actions};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// A picture, large.
    Preview { url: String, title: String },
    Invite,
    Collection,
    Post,
    Event,
    Profile,
    Media,
    Roles,
    Gallery,
    GalleryImage,
    Rename { location: String },
    CalendarLink { location: String },
    Visits { location: String },
}

/// What is typed into the dialogs.
#[derive(Debug, Clone, Default)]
pub struct Forms {
    /// The invited user's id, a new collection's name or a room's new name.
    pub name: TextEdit,
    pub post: post_form::Form,
    pub event: event_form::Form,
    pub profile: profile_form::Form,
    pub gallery: gallery::Form,
    pub images: image_field::Picker,
    /// A request from a dialog is on its way.
    pub saving: bool,
}

pub fn open(s: &mut State, dialog: Open) {
    s.ui.open = None;
    s.features.groupview.forms.saving = false;
    s.features.groupview.forms.name = TextEdit::default();
    s.features.groupview.dialog = Some(dialog);
}

pub fn close(s: &mut State) {
    s.ui.open = None;
    s.features.groupview.dialog = None;
}

pub fn shell(k: &Kit, layer: &mut Vec<El>, key: &str, title: &str, description: &str, width: f32, body: El) {
    let mut dialog = Dialog::new(key.to_owned(), title.to_owned()).open(true).width(width);
    if !description.is_empty() {
        dialog = dialog.description(description.to_owned());
    }
    // Sized to the body, which keeps the kit's margin and gives way in a short window.
    let body = col().key(format!("{key}-body")).w_full().shrink().min_h(0.0).px(16.0).pb(16.0).child(body);
    dialog.fit().child(body).on_close(|s: &mut State| close(s)).build(k, layer);
}

fn name_of(s: &mut State) -> &mut TextEdit {
    &mut s.features.groupview.forms.name
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let gv = &s.features.groupview;
    let Some(dialog) = &gv.dialog else {
        return;
    };
    // The dialogs act on the group on screen, so they leave with it.
    let shown = s.dialog.active.as_ref().is_some_and(|it| it.kind == Kind::Group && it.entity_id == gv.id);
    if !shown {
        return;
    }
    match dialog {
        Open::Preview { url, title } => preview(s, k, layer, url, title),
        Open::Invite => {
            let body = form("group-invite-form")
                .child(input(k, "group-invite-id", &i18n::display("dialog.group.modal.enter_the_vrchat_user_id_to_invite"), &gv.forms.name, name_of))
                .child(footer(k, &i18n::display("dialog.invite_to_group.invite"), !gv.forms.name.text.trim().is_empty(), None, |s, _| {
                    let id = s.features.groupview.forms.name.text.clone();
                    actions::invite(s, &id);
                }));
            shell(k, layer, "group-invite", &i18n::display("dialog.group.modal.invite_to_group"), "", 420.0, body);
        }
        Open::Collection => {
            let body = form("group-collection-form")
                .child(input(k, "group-collection-name", &i18n::t("ui.groupview.collection_name", "Collection name"), &gv.forms.name, name_of))
                .child(footer(k, &i18n::display("view.my_avatars.modal.create"), !gv.forms.name.text.trim().is_empty(), None, |s, _| {
                    let name = s.features.groupview.forms.name.text.clone();
                    menu::create_collection(s, &name);
                }));
            shell(k, layer, "group-collection", &i18n::display("saved_group_favorites.new_collection"), "", 420.0, body);
        }
        Open::Post => post_form::dialog(s, k, layer),
        Open::Event => event_form_view::dialog(s, k, layer),
        Open::Profile => profile_form::dialog(s, k, layer),
        Open::Media => profile_form::media_dialog(s, k, layer),
        Open::Roles => roles_view::dialog(s, k, layer),
        Open::Gallery => gallery_view::form_dialog(s, k, layer),
        Open::GalleryImage => gallery_view::image_dialog(s, k, layer),
        Open::Rename { location } => instance_actions::rename_dialog(s, k, layer, location),
        Open::CalendarLink { location } => instance_actions::link_dialog(s, k, layer, location),
        Open::Visits { location } => super::visits::dialog(s, k, layer, location),
    }
}

fn preview(s: &State, k: &Kit, layer: &mut Vec<El>, url: &str, title: &str) {
    let picture = el().key("group-preview").w_full().h(420.0).shrink().min_h(0.0).radius(8.0);
    let picture = match s.ui.images.get(&s.backend, url, 1024.0) {
        Some(pixels) => picture.pixels_fit(&pixels, SurfaceFit::Fit),
        None => picture.fill(k.c.surface_raised),
    };
    shell(k, layer, "group-preview-dialog", title, "", 720.0, picture);
}

/// Whether the dialog being answered is still up for the same group.
pub fn done(s: &mut State, id: &str, generation: u64, result: Result<(), String>, done: &str, failed: &str) -> bool {
    s.features.groupview.forms.saving = false;
    match result {
        Ok(()) => {
            s.ui.toasts.success(done);
            let current = s.features.groupview.is(id, generation);
            if current {
                close(s);
            }
            current
        }
        Err(error) => {
            s.ui.toasts.error(i18n::labelled(failed, &error));
            false
        }
    }
}

