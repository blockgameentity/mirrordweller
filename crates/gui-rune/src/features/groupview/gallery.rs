//! The group's photo galleries: who may do what, their pictures and changes.

use std::collections::BTreeMap;

use rune::TextEdit;
use serde_json::{Value, json};

use super::api::group_call;
use super::editor::{self, Open};
use super::model::{can, list, str_of, strings};
use super::{image_field, load};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

/// One gallery's pictures, as far as they have arrived.
#[derive(Debug, Clone, Default)]
pub struct Pictures {
    pub load: Load,
    pub rows: Vec<Value>,
}

#[derive(Debug, Clone, Default)]
pub struct Gallery {
    pub selected: String,
    pub pictures: BTreeMap<String, Pictures>,
}

#[derive(Debug, Clone, Default)]
pub struct Form {
    /// Empty for a new gallery.
    pub id: String,
    pub name: TextEdit,
    pub description: TextEdit,
    pub members_only: bool,
}

pub const NAME_MAX: usize = 64;
pub const DESCRIPTION_MAX: usize = 512;
const PAGE: usize = 100;

pub fn galleries(group: &Value) -> Vec<&Value> {
    let rows = group["galleries"].as_array().map(Vec::as_slice).unwrap_or_default();
    rows.iter().filter(|gallery| !str_of(gallery, "id").is_empty()).collect()
}

/// The chosen gallery, or the first.
pub fn selected(s: &State) -> Option<&Value> {
    let galleries = galleries(&s.features.groupview.profile);
    let chosen = &s.features.groupview.gallery.selected;
    galleries.iter().find(|it| str_of(it, "id") == chosen).or_else(|| galleries.first()).copied()
}

pub fn visibility(gallery: &Value) -> &'static str {
    if gallery["membersOnly"].as_bool() != Some(true) {
        "public"
    } else if strings(&gallery["roleIdsToView"]).is_empty() {
        "members"
    } else {
        "roles"
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rights {
    /// Create and delete galleries.
    pub manage_all: bool,
    pub manage: bool,
    pub submit: bool,
}

pub fn rights(group: &Value, gallery: Option<&Value>, me: &str) -> Rights {
    let owner = !me.is_empty() && str_of(group, "ownerId") == me;
    let manage_all = owner || can(group, "group-galleries-manage");
    let mine = strings(&group["myMember"]["roleIds"]);
    let holds = |key: &str| {
        gallery.is_some_and(|gallery| strings(&gallery[key]).iter().any(|id| mine.contains(id)))
    };
    let manage = manage_all || holds("roleIdsToManage");
    Rights { manage_all, manage, submit: manage || holds("roleIdsToSubmit") }
}

/// Whether `me` may take this picture out.
pub fn removable(rights: Rights, image: &Value, me: &str) -> bool {
    rights.manage || (!me.is_empty() && str_of(image, "submittedByUserId") == me)
}

pub fn ensure(s: &mut State) {
    let ids: Vec<String> =
        galleries(&s.features.groupview.profile).iter().map(|it| str_of(it, "id").to_owned()).collect();
    for id in ids {
        let known = s.features.groupview.gallery.pictures.get(&id).map(|it| it.load.clone());
        if matches!(known, None | Some(Load::Idle | Load::Failed(_))) {
            fetch(s, id, 0, Vec::new());
        }
    }
}

pub fn reload(s: &mut State) {
    s.features.groupview.gallery.pictures.clear();
    ensure(s);
}

fn fetch(s: &mut State, gallery: String, offset: usize, mut rows: Vec<Value>) {
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    s.features.groupview.gallery.pictures.entry(gallery.clone()).or_default().load = Load::Loading;
    let input = json!({ "groupId": id, "galleryId": gallery, "n": PAGE, "offset": offset });
    group_call!(s, gallery, input, move |s: &mut State, result: Result<Value, String>, _| {
        if !s.features.groupview.is(&id, generation) {
            return;
        }
        match result {
            Ok(body) => {
                let page = list(body, "images");
                let length = page.len();
                rows.extend(page);
                let pictures = s.features.groupview.gallery.pictures.entry(gallery.clone()).or_default();
                pictures.rows = rows.clone();
                if length >= PAGE && rows.len() < 5000 {
                    fetch(s, gallery, offset + length, rows);
                } else {
                    pictures.load = Load::Ready;
                }
            }
            Err(error) => {
                s.features.groupview.gallery.pictures.entry(gallery).or_default().load = Load::Failed(error);
            }
        }
    });
}

pub fn open_form(s: &mut State, gallery: Option<&Value>) {
    editor::open(s, Open::Gallery);
    s.features.groupview.forms.gallery = gallery.map_or_else(Form::default, |gallery| Form {
        id: str_of(gallery, "id").to_owned(),
        name: TextEdit::new(str_of(gallery, "name").to_owned()),
        description: TextEdit::new(str_of(gallery, "description").to_owned()),
        members_only: gallery["membersOnly"].as_bool() == Some(true),
    });
}

fn params(form: &Form) -> Value {
    json!({
        "name": form.name.text.trim(),
        "description": form.description.text.trim(),
        "membersOnly": form.members_only,
    })
}

pub fn save(s: &mut State) {
    let form = s.features.groupview.forms.gallery.clone();
    if form.name.text.trim().is_empty() || s.features.groupview.forms.saving {
        return;
    }
    s.features.groupview.forms.saving = true;
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let creating = form.id.is_empty();
    let land = move |s: &mut State, result: Result<Value, String>, _: &mut rune::Tx| {
        let done = if creating { "dialog.group.gallery.created" } else { "dialog.group.gallery.saved" };
        let failed = i18n::display("dialog.group.gallery.save_failed");
        if editor::done(s, &id, generation, result.map(|_| ()), &i18n::display(done), &failed) {
            load::profile(s);
        }
    };
    let group = s.features.groupview.id.clone();
    if creating {
        let input = json!({ "groupId": group, "params": params(&form) });
        group_call!(s, create_gallery, input, land);
    } else {
        let input = json!({ "groupId": group, "galleryId": form.id, "params": params(&form) });
        group_call!(s, edit_gallery, input, land);
    }
}

pub fn open_add(s: &mut State) {
    editor::open(s, Open::GalleryImage);
    image_field::open(s, "");
}

pub fn add(s: &mut State) {
    let file = s.features.groupview.forms.images.id.text.trim().to_owned();
    let Some(gallery) = selected(s).map(|it| str_of(it, "id").to_owned()) else {
        return;
    };
    if file.is_empty() || s.features.groupview.forms.saving {
        return;
    }
    s.features.groupview.forms.saving = true;
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let input = json!({ "groupId": id, "galleryId": gallery, "fileId": file });
    group_call!(s, add_gallery_image, input, move |s: &mut State, result: Result<Value, String>, _| {
        let pending = result.as_ref().is_ok_and(|body| body["approved"].as_bool() == Some(false));
        let done = if pending {
            "dialog.group.gallery.image_pending_approval"
        } else {
            "dialog.group.gallery.image_added"
        };
        let failed = i18n::display("dialog.group.gallery.save_failed");
        if editor::done(s, &id, generation, result.map(|_| ()), &i18n::display(done), &failed) {
            fetch(s, gallery, 0, Vec::new());
        }
    });
}

pub fn delete(s: &mut State, gallery: String) {
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let input = json!({ "groupId": id, "galleryId": gallery });
    group_call!(s, delete_gallery, input, move |s: &mut State, result: Result<Value, String>, _| {
        let done = i18n::display("dialog.group.gallery.deleted");
        let failed = i18n::display("dialog.group.gallery.delete_failed");
        if super::api::settle(s, &id, generation, result, &done, &failed) {
            s.features.groupview.gallery.pictures.remove(&gallery);
            load::profile(s);
        }
    });
}

pub fn delete_image(s: &mut State, gallery: String, image: String) {
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let input = json!({ "groupId": id, "galleryId": gallery, "imageId": image });
    group_call!(s, delete_gallery_image, input, move |s: &mut State, result: Result<Value, String>, _| {
        let done = i18n::display("dialog.group.gallery.image_deleted");
        let failed = i18n::display("dialog.group.gallery.delete_failed");
        if super::api::settle(s, &id, generation, result, &done, &failed) {
            if let Some(pictures) = s.features.groupview.gallery.pictures.get_mut(&gallery) {
                pictures.rows.retain(|row| str_of(row, "id") != image);
            }
        }
    });
}
