//! The status dialog: status, status text, what was used before and presets.

use rune::{El, TextEdit, Tx, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, IconButton, IconButtonVariant, Kit, TextInput};

use super::{host, model, presets, widgets};
use crate::i18n;
use crate::state::State;
use crate::ui::{chip, icons, status_color};

pub(super) const NAME: &str = "status";

fn close(s: &mut State) {
    if s.ui.is_open(NAME) {
        s.ui.open = None;
    }
}

/// Status, status text and presets arrive when the dialog first appears.
fn opened(s: &mut State, _tx: &mut Tx) {
    let user = host::me(s);
    s.features.selfprofile.draft_status(&user);
    presets::fetch(s);
}

fn submit(s: &mut State, _tx: &mut Tx) {
    let draft = &s.features.selfprofile.status;
    let status = model::normalize_status(&draft.status);
    let user = host::me(s);
    if status.is_empty() || (status == "offline" && !model::is_moderator(&user)) {
        s.ui.toasts.error(i18n::display("dialog.user.label.please_choose_a_valid_social_status"));
        return;
    }
    let words = model::clip(&draft.text.text, model::STATUS_TEXT_LIMIT);
    let params = serde_json::json!({ "status": status, "statusDescription": words });
    host::patch_then(
        s,
        params,
        i18n::display("dialog.user.success.status_updated"),
        "dialog.user.toast.failed_to_update_social_status",
        |s, _tx| close(s),
    );
}

fn set_text(s: &mut State, words: String) {
    s.features.selfprofile.status.text = TextEdit::new(words);
}

fn choices(s: &State, k: &Kit, user: &serde_json::Value) -> El {
    let chosen = s.features.selfprofile.status.status.as_str();
    let rows = model::statuses(user).into_iter().map(|(value, key)| {
        let label = i18n::display(key);
        let on = value == chosen;
        row()
            .key(format!("status-{value}"))
            .role("radio")
            .checked(on)
            .label(label.clone())
            .w_full()
            .h(30.0)
            .px(8.0)
            .gap(8.0)
            .items_center()
            .radius(k.radius.sm)
            .fill(if on { k.c.hover } else { rune::Color::TRANSPARENT })
            .hover_fill(k.c.hover)
            .on_press(move |s: &mut State| s.features.selfprofile.status.status = value.to_owned())
            .child(rune::el().size(10.0, 10.0).radius(5.0).fill(status_color(value)))
            .child(text(label).font(k.ty.ui).color(k.c.text_base))
            .child(spacer())
            .children(on.then(|| rune::icon(&icons::CHECK, 14.0).color(k.c.icon_accent)))
    });
    col().key("status-choices").w_full().gap(2.0).children(rows)
}

fn words(s: &State, k: &Kit) -> El {
    let edit = &s.features.selfprofile.status.text;
    let mut field = TextInput::new(edit)
        .label(i18n::display("dialog.user.description.status_description"))
        .placeholder(i18n::display("dialog.user.description.status_description"))
        .on_edit(|s: &mut State| &mut s.features.selfprofile.status.text)
        .on_change(|s: &mut State, _tx| {
            let edit = &mut s.features.selfprofile.status.text;
            widgets::limit(edit, model::STATUS_TEXT_LIMIT);
        })
        .on_submit(submit);
    if !edit.text.is_empty() {
        field = field.trailing(
            IconButton::new(&icons::X)
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .label(i18n::display("dialog.user.description.clear_status_description"))
                .help(i18n::display("dialog.user.description.clear_status_description"))
                .on_press(|s: &mut State| set_text(s, String::new()))
                .build(k)
                .key("status-clear"),
        );
    }
    let count = edit.text.chars().count();
    col()
        .w_full()
        .gap(4.0)
        .child(field.build(k).key("status-text").w_full())
        .child(widgets::counter(k, count, model::STATUS_TEXT_LIMIT))
}

fn history(k: &Kit, user: &serde_json::Value) -> El {
    let rows = model::history(user);
    let chips: Vec<El> = rows
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let chosen = entry.clone();
            chip(k, &format!("history-{index}"), &entry, false, move |s, _tx| {
                set_text(s, model::clip(&chosen, model::STATUS_TEXT_LIMIT));
            })
        })
        .collect();
    let content = if chips.is_empty() {
        widgets::note(k, &i18n::display("dialog.user.empty.no_status_history"))
    } else {
        row().w_full().gap(6.0).flex_wrap().children(chips)
    };
    widgets::block(k, &i18n::display("dialog.user.label.status_history"), None, content)
}

fn preset_list(s: &State, k: &Kit) -> El {
    let rows: Vec<El> = s
        .features
        .selfprofile
        .presets
        .iter()
        .enumerate()
        .map(|(index, preset)| {
            let status = if preset.status.is_empty() { "active" } else { preset.status.as_str() };
            let words = model::clip(preset.text.as_deref().unwrap_or_default(), 32);
            let label = if words.is_empty() {
                i18n::display(model::status_key(status))
            } else {
                words.clone()
            };
            let spoken = i18n::display_with("accessibility.apply_status_preset", &[("preset", &label)]);
            let status = status.to_owned();
            let apply = row()
                .key(format!("preset-{index}"))
                .role("button")
                .label(spoken)
                .h(26.0)
                .px(8.0)
                .gap(6.0)
                .items_center()
                .hover_fill(k.c.hover)
                .on_press(move |s: &mut State| {
                    s.features.selfprofile.status.status.clone_from(&status);
                    set_text(s, words.clone());
                })
                .child(rune::el().size(8.0, 8.0).radius(4.0).fill(status_color(&preset.status)))
                .child(text(label).font(k.ty.ui_compact).color(k.c.text_base));
            row()
                .items_center()
                .radius(13.0)
                .border(1.0, k.c.border_muted)
                .clip_rounded(13.0)
                .child(apply)
                .child(
                    IconButton::new(&icons::X)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label(i18n::display("accessibility.remove_status_preset"))
                        .help(i18n::display("accessibility.remove_status_preset"))
                        .on_press(move |s: &mut State| presets::remove(s, index))
                        .build(k)
                        .key(format!("preset-remove-{index}")),
                )
        })
        .collect();
    let content = if rows.is_empty() {
        widgets::note(k, &i18n::t("ui.selfprofile.no_presets", "Save a status here to reuse it later."))
    } else {
        row().w_full().gap(6.0).flex_wrap().children(rows)
    };
    let save = Button::new(i18n::display("dialog.user.action.save_preset"))
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Small)
        .icon(&icons::BOOKMARK)
        .on_press(presets::save)
        .build(k)
        .key("preset-save");
    widgets::block(k, &i18n::display("dialog.social_status.presets"), Some(save), content)
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let user = host::me(s);
    let body = col()
        .key("status-body")
        .w_full()
        .max_h(400.0)
        .shrink()
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .px(16.0)
        .pt(2.0)
        .gap(12.0)
        .on_mount(opened)
        .child(words(s, k))
        .child(choices(s, k, &user))
        .child(history(k, &user))
        .child(preset_list(s, k));
    let footer = widgets::footer(
        k,
        row()
            .gap(8.0)
            .child(
                Button::new(i18n::display("common.actions.cancel"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(close)
                    .build(k)
                    .key("status-cancel"),
            )
            .child(
                Button::new(i18n::display("dialog.user.action.update"))
                    .variant(ButtonVariant::Submit)
                    .disabled(s.features.selfprofile.busy)
                    .on_press_tx(submit)
                    .build(k)
                    .key("status-update"),
            ),
    );
    Dialog::new("selfprofile-status", i18n::display("dialog.user.action.edit_social_status"))
        .open(true)
        .width(400.0)
        .fit()
        .child(body)
        .child(footer)
        .on_close(close)
        .build(k, layer);
}
