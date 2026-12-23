//! Content warnings, for this avatar and any other of mine picked with it.

use std::collections::BTreeSet;

use rune::{El, GrowthSpec, ScrollSpec, SurfaceFit, TextEdit, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Kit, Spinner, TextArea};
use serde_json::Value;
use vrcx_0_application::avatars::MyAvatarsInput;
use vrcx_0_application::social::AvatarContentTagsBatchInput;

use super::editor::{self, Editor, Fields};
use super::model::Row;
use super::Source;
use crate::i18n;
use crate::state::State;

const OPTIONS: [(&str, &str); 5] = [
    ("content_horror", "dialog.world.tags.content_horror"),
    ("content_gore", "dialog.world.tags.content_gore"),
    ("content_violence", "dialog.world.tags.content_violence"),
    ("content_adult", "dialog.world.tags.content_adult"),
    ("content_sex", "dialog.world.tags.content_sex"),
];
const ROW: f32 = 44.0;

#[derive(Debug, Clone)]
pub struct Form {
    id: String,
    /// The avatar it was opened for, then my others.
    avatars: Vec<Row>,
    picked: BTreeSet<String>,
    loading: bool,
}

/// `horror, content_gore` as `content_horror`, `content_gore`, each once.
#[must_use]
pub fn content_tags(csv: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in csv.split(',') {
        let name = entry.trim().to_lowercase();
        let name = name.strip_prefix("content_").unwrap_or(&name);
        let tag = format!("content_{name}");
        if !name.is_empty() && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}

fn content_csv(tags: &[String]) -> String {
    tags.iter().filter_map(|tag| tag.strip_prefix("content_")).collect::<Vec<_>>().join(",")
}

impl Form {
    #[must_use]
    pub fn new(row: Row) -> (Self, Fields) {
        let fields = Fields {
            content_tags: TextEdit::new(content_csv(&row.vrc_tags)),
            ..Fields::default()
        };
        let form = Self {
            id: row.id.clone(),
            picked: [row.id.clone()].into(),
            avatars: vec![row],
            loading: true,
        };
        (form, fields)
    }

    fn add(&mut self, rows: impl IntoIterator<Item = Row>) {
        for row in rows {
            if row.id != self.id && !row.licensed {
                self.avatars.push(row);
            }
        }
        self.loading = false;
    }
}

fn form_mut(s: &mut State) -> Option<&mut Form> {
    match &mut s.features.avatars.editor {
        Some(Editor::Content(form)) => Some(form),
        _ => None,
    }
}

/// My avatars: the page's list when it has one, else asked for.
pub fn load_own(s: &mut State) {
    let slice = &s.features.avatars;
    if slice.source == Source::Own && !slice.rows.is_empty() {
        let rows = slice.rows.clone();
        if let Some(form) = form_mut(s) {
            form.add(rows);
        }
        return;
    }
    let generation = slice.editor_generation;
    s.backend.call(
        "app__my_avatars_get",
        |host| async move {
            let input = MyAvatarsInput {
                current_avatar_id: String::new(),
                previous_avatar_swap_time: 0.0,
            };
            host.avatars().my_avatars(input).await
        },
        move |s, result: Result<Vec<Value>, String>, _| {
            if s.features.avatars.editor_generation != generation {
                return;
            }
            let rows = match result {
                Ok(values) => values.iter().filter_map(|it| Row::parse(it, false)).collect(),
                Err(error) => {
                    s.ui.toasts.error(format!(
                        "{}: {error}",
                        i18n::display(
                            "dialog.avatar_owner_edit_dialogs.toast.failed_to_load_own_avatars"
                        )
                    ));
                    Vec::new()
                }
            };
            if let Some(form) = form_mut(s) {
                form.add(rows);
            }
        },
    );
}

fn save(s: &mut State) {
    let tags = content_tags(&s.features.avatars.fields.content_tags.text);
    let Some(ids) = form_mut(s).map(|form| form.picked.iter().cloned().collect::<Vec<_>>()) else {
        return;
    };
    editor::saving(s, true);
    let generation = s.features.avatars.editor_generation;
    s.backend.call(
        "app__avatar_content_tags_batch",
        move |host| async move {
            let input = AvatarContentTagsBatchInput { avatar_ids: ids, content_tags: tags };
            host.run_avatar_content_tags_batch(input).await
        },
        move |s, result, _| {
            editor::saving(s, false);
            let result = match result {
                Ok(result) => result,
                Err(error) => {
                    s.ui.toasts.error(error);
                    return;
                }
            };
            for entity in result.items.iter().filter_map(|item| item.entity.as_ref()) {
                if let Ok(value) = serde_json::to_value(entity) {
                    super::changed(s, &value);
                }
            }
            if result.failed == 0 {
                editor::done(s, generation);
                s.ui.toasts.success(i18n::display(
                    "dialog.avatar.success.avatar_content_tags_updated",
                ));
                return;
            }
            let message = result
                .last_error
                .unwrap_or_else(|| "Failed to update avatar content tags.".to_owned());
            let (back, stuck) = (result.rolled_back.to_string(), result.rollback_failed.to_string());
            let said = if result.applied_before_failure == 0 {
                message
            } else if result.rollback_failed > 0 {
                i18n::display_with(
                    "dialog.avatar_owner_edit_dialogs.dynamic.value_rolled_back_value_avatar_s_but_value_rollback",
                    &[("value", &message), ("value2", &back), ("value3", &stuck)],
                )
            } else {
                i18n::display_with(
                    "dialog.avatar_owner_edit_dialogs.dynamic.value_rolled_back_value_avatar_s",
                    &[("value", &message), ("value2", &back)],
                )
            };
            s.ui.toasts.error(said);
        },
    );
}

fn options(s: &State, k: &Kit) -> El {
    let chosen = content_tags(&s.features.avatars.fields.content_tags.text);
    let boxes = OPTIONS.iter().map(|(tag, key)| {
        let tag = *tag;
        Checkbox::new(chosen.iter().any(|it| it == tag))
            .label(i18n::display(key))
            .on_toggle(move |s: &mut State| {
                let edit = &mut s.features.avatars.fields.content_tags;
                let mut tags = content_tags(&edit.text);
                match tags.iter().position(|it| it == tag) {
                    Some(at) => {
                        tags.remove(at);
                    }
                    None => tags.push(tag.to_owned()),
                }
                *edit = TextEdit::new(content_csv(&tags));
            })
            .build(k)
            .key(tag)
    });
    row().w_full().flex_wrap().gap(12.0).children(boxes)
}

fn line(s: &State, k: &Kit, form: &Form, at: usize) -> El {
    let Some(it) = form.avatars.get(at) else {
        return el();
    };
    let id = it.id.clone();
    let frame = el().size(48.0, 36.0).radius(4.0).fill(k.c.surface_raised);
    let picture = match s.ui.images.get(&s.backend, it.picture(), 48.0) {
        Some(pixels) => frame.clip_rounded(4.0).pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame
            .center()
            .child(rune::icon(&crate::ui::icons::PERSON_STANDING, 16.0).color(k.c.text_muted)),
    };
    let tags = content_csv(&it.vrc_tags);
    let facts = format!(
        "{} · {}",
        it.release_status,
        if tags.is_empty() { "—".to_owned() } else { tags }
    );
    let tick = Checkbox::new(form.picked.contains(&id))
        .label(i18n::display_with("accessibility.select_avatar", &[("avatar", &it.name)]))
        .hide_label()
        .on_toggle(move |s: &mut State| {
            if let Some(form) = self::form_mut(s) {
                if !form.picked.remove(&id) {
                    form.picked.insert(id.clone());
                }
            }
        })
        .build(k)
        .key(format!("content-tick-{}", it.id));
    row()
        .key(format!("content-{}", it.id))
        .w_full()
        .h(ROW)
        .gap(8.0)
        .items_center()
        .child(tick)
        .child(picture)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(it.name.clone()).font(k.ty.ui).color(k.c.text_base).truncate())
                .child(text(facts).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>, form: &Form) {
    let fields = &s.features.avatars.fields;
    let raw = i18n::display("dialog.avatar.label.raw_content_tags");
    let all = form.picked.len() == form.avatars.len();
    let toggle = if all {
        i18n::t("ui.avatars.select_none", "Select none")
    } else {
        i18n::display("common.actions.select_all")
    };
    let mut header = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            Button::new(toggle)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut State| {
                    if let Some(form) = self::form_mut(s) {
                        if form.picked.len() == form.avatars.len() {
                            form.picked.clear();
                        } else {
                            form.picked =
                                form.avatars.iter().map(|it| it.id.clone()).collect();
                        }
                    }
                })
                .build(k)
                .key("content-all"),
        )
        .child(
            text(format!("{} / {}", form.picked.len(), form.avatars.len()))
                .font(k.ty.small)
                .color(k.c.text_muted),
        )
        .child(spacer());
    if form.loading {
        header = header.child(Spinner::new().build(k));
    }
    let count = form.avatars.len();
    let kit = k.clone();
    let list = col()
        .key("content-avatars")
        .w_full()
        .h((count.min(5) as f32) * ROW)
        .scroll(ScrollSpec::default())
        .child(
            col().key("content-avatar-rows").w_full().growth(GrowthSpec::default()).focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
                count,
                ROW,
                |s: &State, i| match &s.features.avatars.editor {
                    Some(Editor::Content(form)) => {
                        form.avatars.get(i).map_or_else(String::new, |it| it.id.clone()).into()
                    }
                    _ => "".into(),
                },
                move |s: &State, i| match &s.features.avatars.editor {
                    Some(Editor::Content(form)) => line(s, &kit, form, i),
                    _ => el(),
                },
            ),
        );
    let body = col()
        .key("avatar-content-form")
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(10.0)
        .child(options(s, k))
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(text(raw.clone()).font(k.ty.small_medium).color(k.c.text_muted))
                .child(
                    TextArea::new(&fields.content_tags)
                        .label(raw)
                        .placeholder("horror,gore,violence,adult,sex")
                        .rows(2)
                        .width(None)
                        .on_edit(|s: &mut State| -> &mut TextEdit {
                            &mut s.features.avatars.fields.content_tags
                        })
                        .build(k)
                        .key("content-raw")
                        .w_full(),
                ),
        )
        .child(header)
        .child(list)
        .child(editor::buttons(
            k,
            s.features.avatars.saving,
            form.loading || form.picked.is_empty(),
            save,
        ))
        .scroll(ScrollSpec::default())
        .shrink()
        .min_h(0.0);
    editor::show(
        k,
        layer,
        "avatar-content",
        i18n::display("dialog.avatar.actions.change_content_tags"),
        Some(i18n::display(
            "dialog.avatar.action.apply_content_tags_to_this_avatar_or_selected_owned_avatars",
        )),
        560.0,
        body,
    );
}
