//! Bio, links, pronouns and languages, saved together.

use rune::{El, Tx, col, row, text};
use rune_kit::{
    Button, ButtonVariant, Combobox, ComboboxOption, ControlSize, IconButton, IconButtonVariant,
    Kit, TextArea, TextInput,
};
use serde_json::{Map, Value, json};

use super::state::{Details, Values};
use super::{editor, host, model, status, widgets};
use crate::i18n;
use crate::profilelimits::PROFILE_LIST_LIMIT;
use crate::state::State;
use crate::store::Load;
use crate::ui::{icons, status_color};

pub(super) fn fetch_languages(s: &mut State) {
    s.features.selfprofile.editor.languages = crate::trust::fallback_language_options();
    host::load(
        s,
        "app__vrchat_config_get",
        |host| async move { host::body(host.vrchat_config().get().await) },
        |s, result, _tx| {
            let editor = &mut s.features.selfprofile.editor;
            let found = result
                .ok()
                .map(|json| crate::trust::language_options_from_config(Some(&json)))
                .filter(|rows| !rows.is_empty());
            match found {
                Some(rows) => editor.languages = rows,
                None => editor.languages_offline = true,
            }
        },
    );
}

fn draft(s: &mut State) -> &mut Details {
    s.features.selfprofile.editor.details.get_or_insert_with(Details::default)
}

/// Sends only what changed, in the order React does.
pub(super) fn save(s: &mut State, _tx: &mut Tx) {
    if !s.features.selfprofile.dirty() {
        return;
    }
    let before = s.features.selfprofile.editor.saved.clone();
    let Some(next) = s.features.selfprofile.editor.details.as_ref().map(Details::values) else {
        return;
    };
    let mut profile = Map::new();
    if next.bio != before.bio {
        profile.insert("bio".into(), json!(next.bio));
    }
    if next.links != before.links {
        profile.insert("bioLinks".into(), json!(next.links));
    }
    let pronouns = (next.pronouns != before.pronouns).then(|| next.pronouns.clone());
    let (remove, add) = model::language_changes(&before.languages, &next.languages);
    let sent = Value::Object(profile.clone());

    host::change(
        s,
        "app__vrchat_current_user_profile_update",
        i18n::display("dialog.user.success.profile_details_updated"),
        "dialog.user.toast.failed_to_update_profile_details",
        move |host| async move {
            let mut user = Value::Null;
            if !profile.is_empty() {
                host::update_profile(&host, Value::Object(profile)).await?;
            }
            if let Some(pronouns) = pronouns {
                user = host::update_user(&host, json!({ "pronouns": pronouns })).await?;
            }
            if !remove.is_empty() {
                user = host::tags(&host, remove, false).await?;
            }
            // One at a time: VRChat keeps the order they were added in.
            for tag in add {
                user = host::tags(&host, vec![tag], true).await?;
            }
            host::refresh(&host).await;
            Ok(user)
        },
        move |s, user: Value, _tx| {
            land(s, &user, &sent, &next);
            if s.ui.is_open(editor::NAME) {
                s.ui.open = None;
            }
        },
    );
}

/// Shows what was saved without waiting for VRChat to repeat it.
fn land(s: &mut State, user: &Value, sent: &Value, next: &Values) {
    if let Some(session) = s.store.session.as_mut() {
        if model::text(user, "id") == session.user_id {
            model::merge(&mut session.user, user);
        }
        model::merge(&mut session.user, sent);
        model::merge(&mut session.user, &json!({ "pronouns": next.pronouns }));
    }
    let me = &mut s.features.selfprofile;
    if me.appearance.is_object() {
        model::merge(&mut me.appearance, sent);
        model::merge(&mut me.appearance, &json!({ "pronouns": next.pronouns }));
    }
    me.editor.saved = next.clone();
    me.editor.details = Some(Details::of(next));
}

fn status_line(k: &Kit, user: &Value) -> El {
    let state = model::normalize_status(model::text(user, "status"));
    let words = match model::text(user, "statusDescription") {
        "" => i18n::display(model::status_key(state)),
        words => words.to_owned(),
    };
    let line = row()
        .key("profile-status")
        .role("button")
        .label(i18n::display("dialog.user.action.edit_social_status"))
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(k.radius.sm)
        .border(1.0, k.c.border_muted)
        .hover_fill(k.c.hover)
        .on_press(|s: &mut State| s.ui.open = Some(status::NAME.to_owned()))
        .child(rune::el().size(10.0, 10.0).radius(5.0).fill(status_color(state)))
        .child(
            text(words).font(k.ty.ui).color(k.c.text_base).truncate().grow(1.0).shrink().min_w(0.0),
        )
        .child(rune::icon(&icons::PENCIL, 14.0).color(k.c.text_muted));
    widgets::block(k, &i18n::display("dialog.user.label.social_status"), None, line)
}

fn counted(k: &Kit, count: usize, limit: usize) -> El {
    text(format!("{count}/{limit}")).font(k.ty.small).color(k.c.text_faint)
}

fn languages(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Details) -> El {
    let editor = &s.features.selfprofile.editor;
    let name = |key: &str| {
        editor.languages.iter().find(|(known, _)| known == key).map_or_else(
            || crate::trust::language_display_name(key),
            |(_, name)| name.clone(),
        )
    };
    let chosen = draft.languages.iter().enumerate().map(|(index, key)| {
        row()
            .h(28.0)
            .pl(10.0)
            .pr(2.0)
            .gap(2.0)
            .items_center()
            .radius(14.0)
            .fill(k.c.surface_raised)
            .child(text(name(key)).font(k.ty.ui_compact).color(k.c.text_base))
            .child(
                IconButton::new(&icons::X)
                    .variant(IconButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .label(i18n::t("ui.selfprofile.remove_language", "Remove {name}").replace("{name}", &name(key)))
                    .help(i18n::display("common.actions.remove"))
                    .on_press(move |s: &mut State| {
                        let languages = &mut draft_languages(s);
                        if index < languages.len() {
                            languages.remove(index);
                        }
                    })
                    .build(k)
                    .key(format!("language-remove-{index}")),
            )
    });
    let mut line = row().w_full().gap(6.0).items_center().flex_wrap().children(chosen);
    if draft.languages.len() < PROFILE_LIST_LIMIT {
        let options: Vec<ComboboxOption> = editor
            .languages
            .iter()
            .filter(|(key, _)| !draft.languages.contains(key))
            .map(|(key, name)| {
                ComboboxOption::new(key.clone(), format!("{name} ({})", key.to_uppercase()))
            })
            .collect();
        let picker = Combobox::new("profile-language", &editor.combo, &options, |s: &mut State| {
            &mut s.features.selfprofile.editor.combo
        })
        .label(i18n::display("dialog.user.action.select_language"))
        .placeholder(i18n::display("dialog.user.action.select_language"))
        .empty_message(i18n::display("dialog.user.empty.no_results"))
        .width(240.0)
        .max_height(240.0)
        .on_choose(|s: &mut State, key: &str, _tx| {
            let languages = draft_languages(s);
            if languages.len() < PROFILE_LIST_LIMIT && !languages.iter().any(|known| known == key) {
                languages.push(key.to_owned());
            }
        })
        .build(k, layer);
        line = line.child(picker);
    }
    let body = col().w_full().gap(4.0).child(line).children(editor.languages_offline.then(|| {
        widgets::note(
            k,
            &i18n::display(
                "dialog.user.label.vrchat_language_list_unavailable_using_local_language_codes",
            ),
        )
    }));
    let count = counted(k, draft.languages.len(), PROFILE_LIST_LIMIT);
    widgets::block(k, &i18n::display("dialog.user.label.languages"), Some(count), body)
}

fn draft_languages(s: &mut State) -> &mut Vec<String> {
    &mut draft(s).languages
}

fn links(k: &Kit, draft_now: &Details) -> El {
    let many = draft_now.links.len() > 1;
    let rows = draft_now.links.iter().enumerate().map(|(index, edit)| {
        let field = TextInput::new(edit)
            .label(format!("{} {}", i18n::display("dialog.user.label.bio_links"), index + 1))
            .placeholder("https://")
            .on_edit(move |s: &mut State| {
                let links = &mut draft(s).links;
                let last = links.len().saturating_sub(1);
                if links.is_empty() {
                    links.push(Default::default());
                }
                &mut links[index.min(last)]
            })
            .build(k)
            .key(format!("link-{index}"))
            .grow(1.0)
            .shrink()
            .min_w(0.0);
        let remove = IconButton::new(&icons::X)
            .variant(IconButtonVariant::Ghost)
            .label(i18n::display("dialog.user.action.remove_bio_link"))
            .help(i18n::display("dialog.user.action.remove_bio_link"))
            .disabled(!many && edit.text.is_empty())
            .on_press(move |s: &mut State| {
                let links = &mut draft(s).links;
                if index < links.len() {
                    links.remove(index);
                }
                if links.is_empty() {
                    links.push(Default::default());
                }
            })
            .build(k)
            .key(format!("link-remove-{index}"));
        row().w_full().gap(4.0).items_center().child(field).child(remove)
    });
    let add = (draft_now.links.len() < PROFILE_LIST_LIMIT).then(|| {
        Button::new(i18n::display("dialog.user.action.add_bio_link"))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .icon(&icons::PLUS)
            .on_press(|s: &mut State| draft(s).links.push(Default::default()))
            .build(k)
            .key("link-add")
    });
    widgets::block(
        k,
        &i18n::display("dialog.user.label.bio_links"),
        add,
        col().w_full().gap(6.0).children(rows),
    )
}

pub(super) fn view(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let me = &s.features.selfprofile;
    let Some(now) = me.editor.details.as_ref() else {
        return editor::waiting(k, &me.load, |s, _| host::fetch_appearance(s));
    };
    // Without the profile endpoint the draft rests on what the session knows.
    let warning = match &me.load {
        Load::Failed(error) => Some(text(error.clone()).font(k.ty.small).color(k.c.danger.fg).wrap()),
        _ => None,
    };
    let bio = TextArea::new(&now.bio)
        .label(i18n::display("dialog.user.label.bio"))
        .placeholder(i18n::display("dialog.bio.bio_placeholder"))
        .rows(5)
        .on_edit(|s: &mut State| &mut draft(s).bio)
        .on_change(|s: &mut State, _tx| widgets::limit(&mut draft(s).bio, model::BIO_LIMIT))
        .build(k)
        .key("bio")
        .w_full();
    let pronouns = TextInput::new(&now.pronouns)
        .label(i18n::display("dialog.user.label.pronouns"))
        .placeholder(i18n::display("dialog.pronouns.pronouns_placeholder"))
        .on_edit(|s: &mut State| &mut draft(s).pronouns)
        .on_change(|s: &mut State, _tx| {
            widgets::limit(&mut draft(s).pronouns, model::PRONOUN_LIMIT);
        })
        .build(k)
        .key("pronouns")
        .w_full();
    let user = host::me(s);
    col()
        .w_full()
        .gap(12.0)
        .children(warning)
        .child(status_line(k, &user))
        .child(widgets::block(
            k,
            &i18n::display("dialog.user.label.bio"),
            Some(counted(k, now.bio.text.chars().count(), model::BIO_LIMIT)),
            bio,
        ))
        .child(links(k, now))
        .child(widgets::block(
            k,
            &i18n::display("dialog.user.label.pronouns"),
            Some(counted(k, now.pronouns.text.chars().count(), model::PRONOUN_LIMIT)),
            pronouns,
        ))
        .child(languages(s, k, layer, now))
}

