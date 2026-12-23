//! Local tags: their colours, how one is drawn, and the dialog that edits them.

use rune::{Color, El, TextEdit, col, el, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, TextInput};
use serde_json::Value;
use vrcx_0_contracts::{AvatarTagInput, AvatarTagsPatchInput};

use super::editor::{self, Editor};
use super::model::Tag;
use crate::avatars::{TAG_COLORS, tag_color};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// `oklch(L C H / a)` or `#rrggbb`, as the web build stores tag colours.
fn parse(value: &str) -> Option<Color> {
    if let Some(hex) = value.strip_prefix('#') {
        let rgb = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6)?;
        return Some(crate::ui::kit::rgb(rgb));
    }
    let body = value.strip_prefix("oklch(")?.strip_suffix(')')?;
    let (body, alpha) = body.split_once('/').unwrap_or((body, "1"));
    let mut parts = body.split_whitespace().map(str::parse::<f32>);
    let (l, c, h) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next().unwrap_or(Ok(0.0)).ok()?);
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let cube = |v: f32| v * v * v;
    let long = cube(l + 0.396_337_78 * a + 0.215_803_76 * b);
    let medium = cube(l - 0.105_561_346 * a - 0.063_854_17 * b);
    let short = cube(l - 0.089_484_18 * a - 1.291_485_5 * b);
    let clamp = |v: f32| v.clamp(0.0, 1.0);
    Some(Color {
        r: clamp(4.076_741_7 * long - 3.307_711_6 * medium + 0.230_969_94 * short),
        g: clamp(-1.268_438 * long + 2.609_757_4 * medium - 0.341_319_4 * short),
        b: clamp(-0.004_196_086 * long - 0.703_418_6 * medium + 1.707_614_7 * short),
        a: alpha.trim().parse().ok()?,
    })
}

/// The solid colour of `tag`: its own when it has one, else from its name.
#[must_use]
pub fn colour(tag: &str, custom: Option<&str>) -> Color {
    let fallback = parse(tag_color(tag).text).unwrap_or(Color::TRANSPARENT);
    custom.and_then(parse).map_or(fallback, |color| Color { a: 1.0, ..color })
}

/// A tag on a wash of its colour.
#[must_use]
pub fn tag_chip(k: &Kit, tag: &str, custom: Option<&str>) -> El {
    let solid = colour(tag, custom);
    row()
        .h(18.0)
        .px(6.0)
        .items_center()
        .radius(4.0)
        .fill(Color { a: 0.22, ..solid })
        .child(text(tag.to_owned()).font(k.ty.small).color(k.c.text_base).truncate())
}

#[derive(Debug, Clone)]
pub struct Form {
    pub id: String,
    pub name: String,
    /// What is stored now, so the save can send the difference.
    previous: Vec<Tag>,
    entries: Vec<Tag>,
}

impl Form {
    #[must_use]
    pub fn new(id: &str, name: &str, tags: Vec<Tag>) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            previous: tags.clone(),
            entries: tags,
        }
    }
}

fn form_mut(s: &mut State) -> Option<&mut Form> {
    match &mut s.features.avatars.editor {
        Some(Editor::Tags(form)) => Some(form),
        _ => None,
    }
}

fn add(s: &mut State) {
    let tag = std::mem::take(&mut s.features.avatars.fields.tag).text.trim().to_owned();
    let Some(form) = form_mut(s) else {
        return;
    };
    if !tag.is_empty() && !form.entries.iter().any(|it| it.tag == tag) {
        form.entries.push(Tag { tag, color: None });
    }
}

fn entries(k: &Kit, form: &Form) -> El {
    let mut list = col().key("avatar-tag-list").w_full().gap(8.0);
    if form.entries.is_empty() {
        let empty = i18n::display("view.my_avatars.empty.this_avatar_has_no_local_tags_yet");
        return list.child(text(empty).font(k.ty.ui).color(k.c.text_muted).wrap().w_full());
    }
    for entry in &form.entries {
        let tag = entry.tag.clone();
        let selected = entry.color.clone();
        let swatches = TAG_COLORS.iter().map(|color| {
            let on = match &selected {
                Some(custom) => custom == color.bg,
                None => tag_color(&tag).name == color.name,
            };
            let (target, name) = (tag.clone(), color.name);
            let bg = color.bg;
            el()
                .key(format!("avatar-tag-{tag}-{name}"))
                .role("button")
                .label(colour_name(color.name))
                .help(colour_name(color.name))
                .checked(on)
                .focusable(true)
                .size(20.0, 20.0)
                .radius(10.0)
                .fill(parse(color.text).unwrap_or(Color::TRANSPARENT))
                .border(if on { 2.0 } else { 0.0 }, k.c.text_base)
                .on_press(move |s: &mut State| {
                    let Some(form) = form_mut(s) else {
                        return;
                    };
                    if let Some(entry) = form.entries.iter_mut().find(|it| it.tag == target) {
                        // The colour its name gives is not stored.
                        entry.color =
                            (tag_color(&target).name != name).then(|| bg.to_owned());
                    }
                })
        });
        let swatches: Vec<El> = swatches.collect();
        let removed = tag.clone();
        let remove = IconButton::new(&icons::X)
            .variant(IconButtonVariant::GhostMuted)
            .label(i18n::display("common.actions.remove"))
            .help(i18n::display("common.actions.remove"))
            .on_press(move |s: &mut State| {
                if let Some(form) = form_mut(s) {
                    form.entries.retain(|it| it.tag != removed);
                }
            })
            .build(k)
            .key(format!("avatar-tag-remove-{tag}"));
        list = list.child(
            col()
                .key(format!("avatar-tag-{tag}"))
                .w_full()
                .gap(4.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(tag_chip(k, &tag, entry.color.as_deref()))
                        .child(spacer())
                        .child(remove),
                )
                .child(row().gap(8.0).flex_wrap().children(swatches)),
        );
    }
    list
}

pub fn dialog(k: &Kit, layer: &mut Vec<El>, saving: bool, typed: &TextEdit, form: &Form) {
    let label = i18n::display("view.my_avatars.action.add_local_tag");
    let input = TextInput::new(typed)
        .label(label.clone())
        .placeholder(i18n::display("view.my_avatars.label.tag_name"))
        .width(None)
        .on_edit(|s: &mut State| -> &mut TextEdit { &mut s.features.avatars.fields.tag })
        .on_submit(|s: &mut State, _| add(s))
        .build(k)
        .key("avatar-tag-input");
    let add_button = Button::new(i18n::display("view.my_avatars.action.add"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .on_press(add)
        .build(k)
        .key("avatar-tag-add");
    let body = col()
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(el().grow(1.0).min_w(0.0).child(input.w_full()))
                .child(add_button),
        )
        .child(entries(k, form))
        .child(editor::buttons(k, saving, false, save))
        .scroll(rune::ScrollSpec::default())
        .shrink()
        .min_h(0.0);
    editor::show(
        k,
        layer,
        "avatar-tags",
        i18n::display("view.my_avatars.label.manage_avatar_tags"),
        Some(form.name.clone()),
        480.0,
        body,
    );
}

fn input(tags: &[Tag]) -> Vec<AvatarTagInput> {
    tags.iter()
        .map(|tag| AvatarTagInput {
            tag: tag.tag.clone(),
            color: tag.color.clone().map_or(Value::Null, Value::String),
        })
        .collect()
}

fn save(s: &mut State) {
    let Some(form) = form_mut(s) else {
        return;
    };
    let (id, name) = (form.id.clone(), form.name.clone());
    let (previous, next) = (form.previous.clone(), form.entries.clone());
    if previous == next {
        s.features.avatars.editor = None;
        return;
    }
    editor::saving(s, true);
    let generation = s.features.avatars.editor_generation;
    let target = id.clone();
    let patch = AvatarTagsPatchInput {
        previous_entries: input(&previous),
        next_entries: input(&next),
    };
    s.backend.blocking(
        "app__avatar_tags_patch",
        move |host| host.local_data().avatar_tags_patch(target, patch).map_err(|e| e.to_string()),
        move |s, result, _| {
            editor::saving(s, false);
            match result {
                Ok(()) => {
                    for row in &mut s.features.avatars.rows {
                        if row.id == id {
                            row.tags.clone_from(&next);
                        }
                    }
                    super::refilter(s);
                    crate::features::avatarview::tagged(s, &id, &next);
                    editor::done(s, generation);
                    s.ui.toasts.success(i18n::display_with(
                        "view.my_avatars.dynamic.updated_local_tags_for_value",
                        &[("value", &name)],
                    ));
                }
                Err(error) => s.ui.toasts.error(format!(
                    "{}: {error}",
                    i18n::display("view.my_avatars.toast.failed_to_update_avatar_tags")
                )),
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_tag_colours_are_read() {
        let red = parse("oklch(0.577 0.245 27 / 0.2)").expect("oklch");
        assert!(red.r > 0.5 && red.g < 0.1 && (red.a - 0.2).abs() < 1e-3);
        let grey = parse("oklch(0.7 0 0)").expect("no alpha");
        assert!((grey.r - grey.b).abs() < 1e-3);
        assert!(parse("#ff0000").is_some());
        assert!(parse("rebeccapurple").is_none());
        assert!((colour("vip", Some("oklch(0.5 0.1 20 / 0.4)")).a - 1.0).abs() < 1e-6);
    }
}

/// What a tag colour is called.
fn colour_name(name: &str) -> String {
    match name {
        "default" => i18n::t("ui.avatars.tag_default", "Default"),
        _ => i18n::display(&format!("view.settings.appearance.theme_color.{name}")),
    }
}
