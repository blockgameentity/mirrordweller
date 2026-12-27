//! Editing the group's profile, and its banner and icon.

use rune::{El, TextEdit, col, row, text};
use rune_kit::{Kit, SegmentedControl};
use serde_json::{Value, json};

use super::editor::{self, Open};
use super::model::{str_of, strings};
use super::widgets::{area, check, footer, form, group, hinted, input, languages, note, problem, scrolling};
use super::{image_field, load};
use crate::i18n;
use crate::profilelimits::PROFILE_LIST_LIMIT;
use crate::state::State;
use crate::store::Load;
use crate::ui::{add_entry, entry};

pub const JOIN_STATES: [&str; 4] = ["open", "request", "invite", "closed"];

#[derive(Debug, Clone, Default)]
pub struct Form {
    pub name: TextEdit,
    pub short_code: TextEdit,
    pub description: TextEdit,
    pub rules: TextEdit,
    pub languages: Vec<String>,
    pub links: Vec<TextEdit>,
    pub join_state: String,
    pub prompt: bool,
}

impl Form {
    pub fn of(group: &Value) -> Self {
        let mut languages = strings(&group["languages"]);
        languages.truncate(PROFILE_LIST_LIMIT);
        let links = strings(&group["links"]).into_iter().take(PROFILE_LIST_LIMIT).map(TextEdit::new);
        Self {
            name: TextEdit::new(str_of(group, "name").to_owned()),
            short_code: TextEdit::new(str_of(group, "shortCode").to_owned()),
            description: TextEdit::new(str_of(group, "description").to_owned()),
            rules: TextEdit::new(str_of(group, "rules").to_owned()),
            languages,
            links: links.collect(),
            join_state: str_of(group, "joinState").to_owned(),
            prompt: group["allowGroupJoinPrompt"].as_bool() == Some(true),
        }
    }

    /// The short code as VRChat spells it.
    pub fn code(&self) -> String {
        self.short_code.text.to_uppercase().chars().filter(char::is_ascii_alphanumeric).collect()
    }

    pub fn name_valid(&self) -> bool {
        self.name.text.trim().chars().count() >= 3
    }

    pub fn code_valid(&self) -> bool {
        (3..=6).contains(&self.code().len())
    }
}

/// The body of an update. `ids` are the banner and icon to keep or change.
pub fn params(form: &Form, banner: &str, icon: &str) -> Value {
    let links: Vec<&str> =
        form.links.iter().map(|link| link.text.trim()).filter(|link| !link.is_empty()).collect();
    json!({
        "name": form.name.text.trim(),
        "shortCode": form.code(),
        "description": form.description.text.trim(),
        "joinState": form.join_state,
        "languages": form.languages,
        "rules": form.rules.text.trim(),
        "links": links,
        "iconId": (!icon.is_empty()).then_some(icon),
        "bannerId": (!banner.is_empty()).then_some(banner),
        "allowGroupJoinPrompt": form.prompt,
    })
}

/// VRChat's update replaces the whole profile, so it needs a known join state.
fn editable(s: &mut State) -> bool {
    let known = JOIN_STATES.contains(&str_of(&s.features.groupview.profile, "joinState"));
    if !known {
        s.ui.toasts.error(i18n::display("dialog.group.toast.failed_to_update_group_profile"));
    }
    known
}

pub fn open(s: &mut State) {
    if editable(s) {
        editor::open(s, Open::Profile);
        s.features.groupview.forms.profile = Form::of(&s.features.groupview.profile);
    }
}

pub fn open_media(s: &mut State) {
    if !editable(s) {
        return;
    }
    editor::open(s, Open::Media);
    image_field::open(s, "");
    image_field::files(s, "icon", |s, result| match result {
        Ok(files) => s.features.groupview.forms.images.icons = Some(files),
        Err(error) => {
            s.features.groupview.forms.images.icons = Some(Vec::new());
            s.ui.toasts.error(error);
        }
    });
}

fn send(s: &mut State, params: Value, close: bool) {
    if s.features.groupview.forms.saving {
        return;
    }
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    s.features.groupview.forms.saving = true;
    let input = json!({ "groupId": id, "params": params });
    super::api::group_call!(s, update, input, move |s: &mut State, result: Result<Value, String>, _| {
        let done = i18n::display("dialog.group.toast.group_profile_updated");
        let failed = i18n::display("dialog.group.toast.failed_to_update_group_profile");
        if close {
            if editor::done(s, &id, generation, result.map(drop), &done, &failed) {
                load::profile(s);
            }
            return;
        }
        s.features.groupview.forms.saving = false;
        if super::api::settle(s, &id, generation, result, &done, &failed) {
            load::profile(s);
        }
    });
}

fn edited(s: &mut State) -> &mut Form {
    &mut s.features.groupview.forms.profile
}

fn link_edit(s: &mut State, at: usize) -> &mut TextEdit {
    let links = &mut edited(s).links;
    if links.len() <= at {
        links.resize_with(at + 1, TextEdit::default);
    }
    &mut links[at]
}

fn links(k: &Kit, form: &Form) -> El {
    let label = i18n::display("dialog.group.info.links");
    let mut list = col().w_full().gap(4.0);
    for (at, link) in form.links.iter().enumerate() {
        let field = rune_kit::TextInput::new(link)
            .label(format!("{label} {}", at + 1))
            .on_edit(move |s: &mut State| link_edit(s, at))
            .build(k)
            .key(format!("profile-link-{at}"));
        let remove = i18n::display("dialog.group.edit.remove_link");
        list = list.child(entry(k, format!("profile-link-remove-{at}"), field, &remove, move |s, _| {
            let links = &mut edited(s).links;
            if at < links.len() {
                links.remove(at);
            }
        }));
    }
    if form.links.len() < PROFILE_LIST_LIMIT {
        list = list.child(add_entry(k, "profile-link-add", &i18n::display("dialog.group.edit.add_link"), |s, _| {
            edited(s).links.push(TextEdit::default());
        }));
    }
    group(k, &label, list)
}

/// The short code, with the number VRChat puts behind it.
fn code(k: &Kit, form: &Form, profile: &Value) -> El {
    let label = i18n::display("dialog.group.edit.short_code");
    let field = rune_kit::TextInput::new(&form.short_code)
        .label(label.clone())
        .on_edit(|s: &mut State| &mut edited(s).short_code)
        .build(k)
        .key("profile-code");
    let number = text(format!(".{}", str_of(profile, "discriminator"))).font(k.ty.ui).color(k.c.text_muted);
    let line = row().w_full().gap(6.0).items_center().child(field.grow(1.0).w(0.0)).child(number);
    let hint = if form.code_valid() {
        note(k, &i18n::display("dialog.group.edit.short_code_hint"))
    } else {
        problem(k, &i18n::t("ui.groupview.code_length", "The short code is 3 to 6 letters or digits"))
    };
    hinted(group(k, &label, line), hint)
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let gv = &s.features.groupview;
    let data = &gv.forms.profile;
    let mut name = input(k, "profile-name", &i18n::display("dialog.group.info.name"), &data.name, |s| &mut edited(s).name);
    if !data.name_valid() {
        name = hinted(name, problem(k, &i18n::t("ui.groupview.name_short", "The name needs at least 3 characters")));
    }
    let mut body = form("group-profile-form")
        .child(name)
        .child(code(k, data, &gv.profile))
        .child(area(k, "profile-description", &i18n::display("dialog.group.overview.description"), &data.description, 4, |s| &mut edited(s).description))
        .child(area(k, "profile-rules", &i18n::display("dialog.group.info.rules"), &data.rules, 4, |s| &mut edited(s).rules))
        .child(languages(
            s, k, layer, "profile-language", &i18n::display("dialog.user.label.languages"),
            &data.languages, PROFILE_LIST_LIMIT, |s, act| act(&mut edited(s).languages),
        ))
        .child(links(k, data));
    let labels: Vec<String> =
        JOIN_STATES.iter().map(|state| i18n::display(&format!("dialog.group.edit.join_state_{state}"))).collect();
    let at = JOIN_STATES.iter().position(|state| *state == data.join_state);
    let join = SegmentedControl::new(&labels, at)
        .label(i18n::display("dialog.group.action.join_state"))
        .on_pick(|s: &mut State, at, _| {
            if let Some(state) = JOIN_STATES.get(at) {
                edited(s).join_state = (*state).to_owned();
            }
        })
        .fit()
        .build(k)
        .key("profile-join-state");
    body = body.child(group(k, &i18n::display("dialog.group.action.join_state"), join));
    // VRChat only asks people to join a group that anyone may join.
    if data.join_state == "open" {
        body = body.child(check(k, "profile-join-prompt", &i18n::display("dialog.group.edit.allow_join_prompt"), data.prompt, true, |s| {
            let form = edited(s);
            form.prompt = !form.prompt;
        }));
    }
    let enabled = !gv.forms.saving && data.name_valid() && data.code_valid();
    let body = form("group-profile-dialog-body")
        .child(scrolling("group-profile", body))
        .child(footer(k, &i18n::display("common.actions.save"), enabled, None, |s, _| {
            let (banner, icon) = {
                let group = &s.features.groupview.profile;
                (str_of(group, "bannerId").to_owned(), str_of(group, "iconId").to_owned())
            };
            let body = params(&s.features.groupview.forms.profile, &banner, &icon);
            send(s, body, true);
        }));
    let title = i18n::display("dialog.group.actions.edit_profile");
    editor::shell(k, layer, "group-profile-dialog", &title, str_of(&gv.profile, "name"), 560.0, body);
}

/// Puts `file` in `field` and keeps the rest of the profile as it is.
fn apply(s: &mut State, field: &str, file: &str) {
    let group = &s.features.groupview.profile;
    let banner = str_of(group, "bannerId").to_owned();
    let icon = str_of(group, "iconId").to_owned();
    let mut body = params(&Form::of(group), &banner, &icon);
    body[field] = Value::String(file.to_owned());
    send(s, body, false);
}

pub fn media_dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let gv = &s.features.groupview;
    let picker = &gv.forms.images;
    let banners = match &picker.load {
        Load::Idle | Load::Loading => image_field::waiting(k),
        Load::Failed(error) => problem(k, error),
        Load::Ready if picker.files.is_empty() => note(k, &i18n::display("dialog.user.profile_media.empty_title")),
        Load::Ready => image_field::grid(s, k, "banner", &picker.files, str_of(&gv.profile, "bannerId"), |s, id| {
            apply(s, "bannerId", id);
        }),
    };
    let icons = match &picker.icons {
        None => image_field::waiting(k),
        Some(icons) if icons.is_empty() => note(k, &i18n::display("dialog.user.profile_media.empty_description")),
        Some(icons) => image_field::grid(s, k, "icon", icons, str_of(&gv.profile, "iconId"), |s, id| {
            apply(s, "iconId", id);
        }),
    };
    let body = form("group-media-form")
        .child(group(k, &i18n::display("dialog.group.label.banner"), banners))
        .child(group(k, &i18n::display("dialog.group.label.group_icon"), icons));
    let body = form("group-media-dialog-body").child(scrolling("group-media", body));
    let title = i18n::display("dialog.group.actions.edit_profile_media");
    editor::shell(k, layer, "group-media-dialog", &title, str_of(&gv.profile, "name"), 560.0, body);
}
