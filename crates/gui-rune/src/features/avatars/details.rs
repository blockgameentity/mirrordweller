//! Editing the name, description, styles and author tags of my own avatar.

use std::collections::BTreeSet;

use rune::{El, ScrollSpec, TextEdit, col, row, text};
use rune_kit::{Kit, Select, TextArea, TextInput};
use serde_json::Value;
use vrcx_0_contracts::vrchat_requests::AvatarUpdateRequest;

use super::actions::{self, answer};
use super::editor::{self, Editor, Fields};
use super::model::{Row, string};
use crate::i18n;
use crate::state::State;

const AUTHOR: &str = "author_tag_";

#[derive(Debug, Clone)]
pub struct Form {
    pub id: String,
    name: String,
    description: String,
    /// The avatar's tags as they are now.
    tags: Vec<String>,
    initial_primary: String,
    initial_secondary: String,
    primary: String,
    secondary: String,
    /// `(id, name)` of VRChat's styles.
    styles: Vec<(String, String)>,
    loading: bool,
    styles_failed: bool,
}

/// `a, B` as `author_tag_a`, `author_tag_b`, each once.
#[must_use]
pub fn author_tags(csv: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in csv.split(',') {
        let name = entry.trim().to_lowercase();
        let name = name.strip_prefix(AUTHOR).unwrap_or(&name);
        let tag = format!("{AUTHOR}{name}");
        if !name.is_empty() && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}

fn author_csv(tags: &[String]) -> String {
    tags.iter().filter_map(|tag| tag.strip_prefix(AUTHOR)).collect::<Vec<_>>().join(",")
}

impl Form {
    #[must_use]
    pub fn new(row: &Row) -> (Self, Fields) {
        let fields = Fields {
            name: TextEdit::new(&row.name),
            description: TextEdit::new(&row.description),
            author_tags: TextEdit::new(author_csv(&row.vrc_tags)),
            ..Fields::default()
        };
        let form = Self {
            id: row.id.clone(),
            name: row.name.clone(),
            description: row.description.clone(),
            tags: row.vrc_tags.clone(),
            initial_primary: row.primary_style.clone(),
            initial_secondary: row.secondary_style.clone(),
            primary: row.primary_style.clone(),
            secondary: row.secondary_style.clone(),
            styles: Vec::new(),
            loading: true,
            styles_failed: false,
        };
        (form, fields)
    }

    /// The request holding only what changed, or `None` when nothing did.
    fn request(&self, fields: &Fields) -> Option<AvatarUpdateRequest> {
        let style = |name: &str| {
            self.styles
                .iter()
                .find(|(_, known)| known == name)
                .map_or_else(|| name.to_owned(), |(id, _)| id.clone())
        };
        let next = author_tags(&fields.author_tags.text);
        let before: BTreeSet<String> =
            author_tags(&author_csv(&self.tags)).into_iter().collect();
        let tags = (before != next.iter().cloned().collect()).then(|| {
            let kept = self.tags.iter().filter(|tag| !tag.starts_with(AUTHOR)).cloned();
            kept.chain(next.clone()).collect::<Vec<_>>()
        });
        let request = AvatarUpdateRequest {
            id: self.id.clone(),
            name: (fields.name.text != self.name).then(|| fields.name.text.clone()),
            description: (fields.description.text != self.description)
                .then(|| fields.description.text.clone()),
            primary_style: (self.primary != self.initial_primary).then(|| style(&self.primary)),
            secondary_style: (self.secondary != self.initial_secondary)
                .then(|| style(&self.secondary)),
            tags,
            release_status: None,
        };
        let empty = request.name.is_none()
            && request.description.is_none()
            && request.primary_style.is_none()
            && request.secondary_style.is_none()
            && request.tags.is_none();
        (!empty).then_some(request)
    }
}

fn form_mut(s: &mut State) -> Option<&mut Form> {
    match &mut s.features.avatars.editor {
        Some(Editor::Details(form)) => Some(form),
        _ => None,
    }
}

pub fn load_styles(s: &mut State) {
    let generation = s.features.avatars.editor_generation;
    s.backend.call(
        "app__vrchat_avatar_styles_get",
        |host| async move {
            let response =
                host.vrchat_remote().avatar_styles().await.map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, result: Result<Value, String>, _| {
            if s.features.avatars.editor_generation != generation {
                return;
            }
            let failed = result.as_ref().err().cloned();
            if let Some(form) = form_mut(s) {
                form.loading = false;
                form.styles_failed = failed.is_some();
                form.styles = result
                    .ok()
                    .and_then(|json| json.as_array().cloned())
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|style| {
                        let id = string(style, "id");
                        let name = ["styleName", "name", "id"]
                            .into_iter()
                            .map(|key| string(style, key))
                            .find(|name| !name.is_empty())?;
                        (!id.is_empty()).then_some((id, name))
                    })
                    .collect();
            }
            if let Some(error) = failed {
                s.ui.toasts.error(i18n::labelled(i18n::display("dialog.avatar.toast.failed_to_load_avatar_styles"), &error));
            }
        },
    );
}

fn save(s: &mut State) {
    let fields = s.features.avatars.fields.clone();
    let Some(request) = form_mut(s).map(|form| form.request(&fields)) else {
        return;
    };
    // Saving runs in the background and says how it went.
    s.features.avatars.editor = None;
    if let Some(request) = request {
        actions::save(
            s,
            request,
            "dialog.avatar.success.avatar_details_updated",
            "dialog.avatar.toast.failed_to_update_avatar_details",
        );
    }
}

fn caption(k: &Kit, label: &str) -> El {
    text(label.to_owned()).font(k.ty.small_medium).color(k.c.text_muted)
}

fn style_select(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    label: String,
    form: &Form,
    primary: bool,
) -> El {
    let current = if primary { &form.primary } else { &form.secondary };
    let none = i18n::display("dialog.avatar.label.none");
    let mut names = vec![none.clone()];
    let known = [&form.initial_primary, &form.initial_secondary]
        .into_iter()
        .chain(form.styles.iter().map(|(_, name)| name));
    for name in known {
        if !name.is_empty() && !names.contains(name) {
            names.push(name.clone());
        }
    }
    let shown = if current.is_empty() { none.clone() } else { current.clone() };
    let control = Select::new(key, &names)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&names))
        .appearance(rune_kit::SelectAppearance::Field)
        .fill()
        .label(label.clone())
        .current(Some(&shown))
        .open(s.ui.is_open(key))
        .on_toggle(move |s: &mut State| s.ui.toggle(key))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, _| {
            s.ui.open = None;
            let value = if picked == none { String::new() } else { picked.to_owned() };
            if let Some(form) = form_mut(s) {
                if primary {
                    form.primary = value;
                } else {
                    form.secondary = value;
                }
            }
        })
        .build(k, layer);
    col().grow(1.0).w(0.0).gap(4.0).child(caption(k, &label)).child(control)
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>, form: &Form) {
    let fields = &s.features.avatars.fields;
    let name_label = i18n::display("dialog.avatar.info.name");
    let description_label = i18n::display("dialog.avatar.info.description");
    let tags_label = i18n::display("dialog.world.info.author_tags");
    let mut body = col()
        .key("avatar-details-form")
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(10.0)
        .child(
            col().w_full().gap(4.0).child(caption(k, &name_label)).child(
                TextInput::new(&fields.name)
                    .label(name_label)
                    .width(None)
                    .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.avatars.fields.name })
                    .build(k)
                    .key("avatar-details-name")
                    .w_full(),
            ),
        )
        .child(
            col().w_full().gap(4.0).child(caption(k, &description_label)).child(
                TextArea::new(&fields.description)
                    .label(description_label)
                    .rows(4)
                    .width(None)
                    .on_edit(|s: &mut State| -> &mut TextEdit {
                        &mut s.features.avatars.fields.description
                    })
                    .build(k)
                    .key("avatar-details-description")
                    .w_full(),
            ),
        );
    let primary = style_select(
        s,
        k,
        layer,
        "avatar-style-primary",
        i18n::display("dialog.set_avatar_styles.primary_style"),
        form,
        true,
    );
    let secondary = style_select(
        s,
        k,
        layer,
        "avatar-style-secondary",
        i18n::display("dialog.set_avatar_styles.secondary_style"),
        form,
        false,
    );
    body = body.child(row().w_full().gap(8.0).child(primary).child(secondary)).child(
        col().w_full().gap(4.0).child(caption(k, &tags_label)).child(
            TextArea::new(&fields.author_tags)
                .label(tags_label)
                .placeholder("tag_one,tag_two")
                .rows(2)
                .width(None)
                .on_edit(|s: &mut State| -> &mut TextEdit {
                    &mut s.features.avatars.fields.author_tags
                })
                .build(k)
                .key("avatar-details-tags")
                .w_full(),
        ),
    );
    if form.styles_failed {
        let note = i18n::display("dialog.avatar.error.style_list_unavailable");
        body = body.child(text(note).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap().w_full());
    }
    let body = body
        .child(editor::buttons(k, s.features.avatars.saving, form.loading, save))
        .scroll(ScrollSpec::default())
        .shrink()
        .min_h(0.0);
    editor::show(
        k,
        layer,
        "avatar-details",
        i18n::display("dialog.avatar.actions.edit_details"),
        Some(i18n::display("dialog.avatar.description.edit_avatar_details_description")),
        560.0,
        body,
    );
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_what_changed_is_sent_and_content_tags_survive() {
        let row = Row::parse(
            &json!({"id": "avtr_1", "name": "Fox", "tags": ["content_horror", "author_tag_a"]}),
            false,
        )
        .expect("row");
        let (form, mut fields) = Form::new(&row);
        assert_eq!(fields.author_tags.text, "a");
        assert!(form.request(&fields).is_none());
        fields.author_tags = TextEdit::new("B, author_tag_a ,b");
        let request = form.request(&fields).expect("changed");
        assert_eq!(request.name, None);
        assert_eq!(
            request.tags,
            Some(vec!["content_horror".into(), "author_tag_b".into(), "author_tag_a".into()])
        );
    }
}
