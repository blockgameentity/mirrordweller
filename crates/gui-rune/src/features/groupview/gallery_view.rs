//! The photos tab and its two dialogs.

use rune::{El, col, row, spacer, text};
use rune_kit::{Badge, ButtonVariant, Kit, Spinner};
use serde_json::Value;

use super::editor::shell;
use super::gallery::{self, DESCRIPTION_MAX, NAME_MAX, Rights};
use super::model::{file_url, first, str_of};
use super::widgets::{area, button, check, footer, form, input, note, problem, scroller};
use super::{head, image_field};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, Confirm};

fn chips(s: &State, k: &Kit, current: &str) -> El {
    let mut chips = row().w_full().gap(4.0).flex_wrap();
    for it in gallery::galleries(&s.features.groupview.profile) {
        let id = str_of(it, "id").to_owned();
        let count = s.features.groupview.gallery.pictures.get(&id).map_or(0, |pictures| pictures.rows.len());
        let label = format!("{} · {count}", str_of(it, "name"));
        let on = id == current;
        chips = chips.child(ui::chip(k, &format!("gallery-{id}"), &label, on, move |s, _| {
            s.features.groupview.gallery.selected = id.clone();
        }));
    }
    chips
}

fn actions(k: &Kit, selected: Option<&Value>, rights: Rights) -> El {
    let mut bar = row().w_full().gap(4.0).flex_wrap().items_center();
    if rights.manage_all {
        bar = bar.child(button(k, "gallery-create", &i18n::display("dialog.group.gallery.create"), ButtonVariant::Neutral, |s, _| {
            gallery::open_form(s, None);
        }));
    }
    if let Some(it) = selected {
        let (id, name) = (str_of(it, "id").to_owned(), str_of(it, "name").to_owned());
        if rights.submit {
            bar = bar.child(button(k, "gallery-add", &i18n::display("dialog.group.gallery.add_image"), ButtonVariant::Neutral, |s, _| {
                gallery::open_add(s);
            }));
        }
        if rights.manage {
            let edit = it.clone();
            bar = bar.child(button(k, "gallery-edit", &i18n::display("dialog.group.gallery.edit"), ButtonVariant::Neutral, move |s, _| {
                gallery::open_form(s, Some(&edit));
            }));
        }
        if rights.manage_all {
            bar = bar.child(button(k, "gallery-delete", &i18n::display("dialog.group.gallery.delete"), ButtonVariant::Danger, move |s, _| {
                let id = id.clone();
                let detail = i18n::display_with("dialog.group.gallery.delete_confirm_description", &[("name", &name)]);
                s.ui.confirm = Some(
                    Confirm::new(
                        i18n::display("dialog.group.gallery.delete_confirm"),
                        detail,
                        i18n::display("common.actions.delete"),
                        move |s, _| gallery::delete(s, id.clone()),
                    )
                    .danger(),
                );
            }));
        }
    }
    bar.child(spacer()).child(button(k, "gallery-refresh", &i18n::display("common.actions.refresh"), ButtonVariant::Neutral, |s, _| {
        gallery::reload(s);
    }))
}

fn picture(s: &State, k: &Kit, at: usize, gallery_id: &str, image: &Value, removable: bool) -> El {
    let url = file_url(image).to_owned();
    let title = match first(image, &["title", "name"]) {
        "" => str_of(&image["user"], "displayName").to_owned(),
        title => title.to_owned(),
    };
    let title = if title.is_empty() { i18n::display("dialog.group.gallery.header") } else { title };
    let mut tile = col()
        .key(format!("picture-{at}"))
        .w(132.0)
        .gap(2.0)
        .child(head::zoomable(s, k, &format!("zoom-{at}"), &url, &title, 132.0, 99.0))
        .child(text(title).font(k.ty.small).color(k.c.text_muted).truncate().w_full());
    if removable {
        let (gallery_id, image_id) = (gallery_id.to_owned(), str_of(image, "id").to_owned());
        tile = tile.child(row().child(button(k, &format!("remove-{at}"), &i18n::display("dialog.group.gallery.delete_image"), ButtonVariant::Neutral, move |s, _| {
            let (gallery_id, image_id) = (gallery_id.clone(), image_id.clone());
            s.ui.confirm = Some(
                Confirm::new(
                    i18n::display("dialog.group.gallery.delete_image_confirm"),
                    String::new(),
                    i18n::display("common.actions.delete"),
                    move |s, _| gallery::delete_image(s, gallery_id.clone(), image_id.clone()),
                )
                .danger(),
            );
        })));
    }
    tile
}

pub fn view(s: &State, k: &Kit, pad: f32) -> El {
    let group = &s.features.groupview.profile;
    let me = s.store.me();
    let selected = gallery::selected(s);
    let rights = gallery::rights(group, selected, me);
    let mut body = col().gap(8.0).child(actions(k, selected, rights));
    let Some(it) = selected else {
        return scroller("group-gallery", pad, body.child(note(k, &i18n::display("dialog.group.gallery.header"))));
    };
    let id = str_of(it, "id");
    body = body.child(chips(s, k, id));
    let kind = i18n::display(&format!("dialog.group.gallery.visibility_{}", gallery::visibility(it)));
    body = body.child(row().child(Badge::new(kind).build(k)));
    if !str_of(it, "description").is_empty() {
        body = body.child(note(k, str_of(it, "description")));
    }
    let empty = gallery::Pictures::default();
    let pictures = s.features.groupview.gallery.pictures.get(id).unwrap_or(&empty);
    if let Load::Failed(error) = &pictures.load {
        body = body.child(problem(k, error));
    }
    let mut grid = row().w_full().gap(8.0).flex_wrap().items_start();
    for (at, image) in pictures.rows.iter().enumerate() {
        grid = grid.child(picture(s, k, at, id, image, gallery::removable(rights, image, me)));
    }
    body = body.child(grid);
    body = match pictures.load {
        Load::Loading => body.child(Spinner::new().build(k)),
        Load::Ready if pictures.rows.is_empty() => {
            body.child(note(k, &i18n::display("dialog.group.empty.no_gallery_images")))
        }
        _ => body,
    };
    scroller("group-gallery", pad, body)
}

pub fn form_dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.groupview.forms.gallery;
    let saving = s.features.groupview.forms.saving;
    let name = data.name.text.trim();
    let valid = !name.is_empty()
        && name.chars().count() <= NAME_MAX
        && data.description.text.chars().count() <= DESCRIPTION_MAX;
    let counter = |key: &str, length: usize, max: usize| format!("{} ({length}/{max})", i18n::display(key));
    let body = form("gallery-form")
        .child(input(
            k,
            "gallery-name",
            &counter("dialog.group.gallery.name", data.name.text.chars().count(), NAME_MAX),
            &data.name,
            |s| &mut s.features.groupview.forms.gallery.name,
        ))
        .child(area(
            k,
            "gallery-description",
            &counter("dialog.group.gallery.description", data.description.text.chars().count(), DESCRIPTION_MAX),
            &data.description,
            3,
            |s| &mut s.features.groupview.forms.gallery.description,
        ))
        .child(check(k, "gallery-members-only", &i18n::display("dialog.group.gallery.members_only"), data.members_only, true, |s| {
            let form = &mut s.features.groupview.forms.gallery;
            form.members_only = !form.members_only;
        }));
    let action = if data.id.is_empty() { "dialog.group.gallery.create" } else { "dialog.group.gallery.edit" };
    let title = i18n::display(action);
    let body = body.child(footer(k, &title, valid && !saving, None, |s, _| gallery::save(s)));
    shell(k, layer, "group-gallery-form", &title, "", 420.0, body);
}

pub fn image_dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let forms = &s.features.groupview.forms;
    let ready = !forms.images.id.text.trim().is_empty() && !forms.saving;
    let title = i18n::display("dialog.group.gallery.add_image");
    let body = form("gallery-image-form")
        .child(super::widgets::scrolling("gallery-image", image_field::view(s, k)))
        .child(footer(k, &title, ready, None, |s, _| gallery::add(s)));
    shell(k, layer, "group-gallery-image", &title, "", 520.0, body);
}
