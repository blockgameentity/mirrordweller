//! The list of templates, with the editor in place, and the dialog that edits
//! every kind.

use chrono::Utc;
use rune::{col, row, spacer, text, El, ScrollSpec, Tx};
use rune_kit::{
    Button, ButtonVariant, Dialog, IconButton, Kit, SegmentedControl, Select, Spinner, TextArea,
};

use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

use super::templates::{self, List, MessageKind, Owner, Template, MAX_LENGTH};
use super::translate;

/// The templates of `list`. With `pick`, a press chooses one; otherwise it edits.
pub(super) fn list(
    k: &Kit,
    layer: &mut Vec<El>,
    s: &State,
    list: &List,
    owner: Owner,
    selected: Option<i32>,
    pick: Option<fn(&mut State, i32)>,
) -> El {
    let note = |message: &str, color| {
        col().w_full().h(96.0).center().child(text(message.to_owned()).font(k.ty.ui).color(color))
    };
    if let Load::Failed(error) = &list.load {
        return note(error, k.c.danger.fg);
    }
    if list.rows.is_empty() {
        return match list.load {
            Load::Loading => {
                col().w_full().h(96.0).center().child(Spinner::new().build(k))
            }
            _ => note(&i18n::display("common.no_data"), k.c.text_muted),
        };
    }
    let mut body = col().w_full().gap(2.0);
    for template in &list.rows {
        let editing = list.editing.filter(|slot| *slot == template.slot);
        body = body.child(match editing {
            Some(_) => editor(k, layer, s, list, owner, template.slot),
            None => entry(k, template, owner, selected, pick),
        });
    }
    col().key("templates").w_full().max_h(360.0).scroll(ScrollSpec::default()).child(body)
}

fn entry(
    k: &Kit,
    template: &Template,
    owner: Owner,
    selected: Option<i32>,
    pick: Option<fn(&mut State, i32)>,
) -> El {
    let slot = template.slot;
    let chosen = selected == Some(slot);
    let message =
        if template.message.is_empty() { "-".to_owned() } else { template.message.clone() };
    let mut line = row()
        .key(format!("template-{slot}"))
        .role("button")
        .label(message.clone())
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(12.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| match pick {
            Some(pick) => pick(s, slot),
            None => templates::begin_edit(s, owner, slot),
        })
        .child(text(slot.to_string()).font(k.ty.small).color(k.c.text_faint).w(20.0))
        .child(text(message).font(k.ty.ui).color(k.c.text_base).grow(1.0).w(0.0).wrap());
    if chosen {
        line = line.fill(k.c.surface_raised);
    }
    let trailing = match templates::cooldown(&template.updated_at, Utc::now()) {
        Some(left) => row()
            .gap(4.0)
            .items_center()
            .label(i18n::display("table.profile.invite_messages.cool_down"))
            .child(rune::icon(&icons::CLOCK, 14.0).color(k.c.icon_faint))
            .child(text(left).font(k.ty.small).color(k.c.text_muted)),
        None => {
            let label = i18n::display_with(
                "dialog.invite_message.dynamic.edit_slot_value",
                &[("value", &slot.to_string())],
            );
            IconButton::new(&icons::PENCIL)
                .label(label.clone())
                .help(label)
                .on_press(move |s: &mut State| templates::begin_edit(s, owner, slot))
                .build(k)
                .key(format!("template-edit-{slot}"))
        }
    };
    line = line.child(trailing);
    if chosen {
        line = line.child(rune::icon(&icons::CHECK, 16.0).color(k.c.icon_base));
    }
    line
}

fn editor(
    k: &Kit,
    layer: &mut Vec<El>,
    s: &State,
    list: &List,
    owner: Owner,
    slot: i32,
) -> El {
    let edit = &s.features.invites.draft;
    let length = edit.text.chars().count();
    let count_color = if length > MAX_LENGTH { k.c.danger.fg } else { k.c.text_muted };
    let mut block = col()
        .key(format!("template-editor-{slot}"))
        .w_full()
        .padding(8.0)
        .gap(6.0)
        .radius(8.0)
        .fill(k.c.surface_raised)
        .child(
            TextArea::new(edit)
                .label(i18n::display_with(
                    "dialog.invite_message.dynamic.edit_slot_value",
                    &[("value", &slot.to_string())],
                ))
                .rows(2)
                .on_edit(|s: &mut State| &mut s.features.invites.draft)
                .build(k)
                .key("template-text"),
        );
    if !list.edit_error.is_empty() {
        block = block.child(text(list.edit_error.clone()).font(k.ty.small).color(k.c.danger.fg).wrap());
    }
    if list.translation.enabled {
        block = block.child(translation(k, layer, s, list, owner, edit.text.trim()));
    }
    let mut buttons = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(text(format!("{length}/{MAX_LENGTH}")).font(k.ty.small).color(count_color))
        .child(spacer());
    if list.saving {
        buttons = buttons.child(Spinner::new().build(k));
    }
    block.child(
        buttons
            .child(
                Button::new(i18n::display("common.actions.cancel"))
                    .variant(ButtonVariant::Ghost)
                    .disabled(list.saving)
                    .on_press(move |s: &mut State| {
                        if let Some(list) = templates::list_mut(s, owner) {
                            list.editing = None;
                        }
                    })
                    .build(k)
                    .key("template-cancel"),
            )
            .child(
                Button::new(i18n::display("dialog.edit_invite_message.save"))
                    .variant(ButtonVariant::Neutral)
                    .disabled(list.saving || length > MAX_LENGTH)
                    .on_press(move |s: &mut State| templates::save_edit(s, owner))
                    .build(k)
                    .key("template-save"),
            ),
    )
}

fn translation(
    k: &Kit,
    layer: &mut Vec<El>,
    s: &State,
    list: &List,
    owner: Owner,
    source: &str,
) -> El {
    const MENU: &str = "invite-language";
    let generation = list.generation;
    let state = &list.translation;
    let names: Vec<&str> = i18n::LANGUAGES.iter().map(|language| language.1).collect();
    let current = i18n::LANGUAGES
        .iter()
        .find(|language| language.0 == state.target)
        .map(|language| language.1);
    let mut picker = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(rune::icon(&icons::LANGUAGES, 16.0).color(k.c.icon_faint))
        .child(
            text(i18n::display("dialog.invite_message.translate.to"))
                .font(k.ty.small)
                .color(k.c.text_muted),
        )
        .child(
            Select::new(MENU, &names)
                .label(i18n::display("dialog.invite_message.translate.to"))
                .current(current)
                .width(150.0)
                .open(s.ui.is_open(MENU))
                .on_toggle(|s: &mut State| s.ui.toggle(MENU))
                .on_close(|s: &mut State| s.ui.open = None)
                .on_choose(move |s: &mut State, name: &str, _tx: &mut Tx| {
                    s.ui.open = None;
                    if let Some(language) = i18n::LANGUAGES.iter().find(|it| it.1 == name) {
                        translate::set_target(s, generation, language.0);
                    }
                })
                .build(k, layer),
        );
    if state.busy {
        picker = picker.child(Spinner::new().build(k));
    }
    let owned = source.to_owned();
    picker = picker.child(
        Button::new(i18n::display("dialog.invite_message.translate.translate"))
            .variant(ButtonVariant::Ghost)
            .disabled(state.busy || source.is_empty())
            .on_press(move |s: &mut State| translate::run(s, generation, owned.clone(), false))
            .build(k)
            .key("translate"),
    );
    let mut block = col().w_full().gap(6.0).child(picker);
    let Some(result) = state
        .result
        .as_ref()
        .filter(|result| result.source == source && result.target == state.target)
    else {
        return block;
    };
    let length = result.text.chars().count();
    let too_long = length > MAX_LENGTH;
    let color = if too_long { k.c.danger.fg } else { k.c.text_muted };
    block = block
        .child(
            row()
                .w_full()
                .child(
                    text(i18n::display("dialog.invite_message.translate.result"))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .grow(1.0),
                )
                .child(text(format!("{length}/{MAX_LENGTH}")).font(k.ty.small).color(color)),
        )
        .child(text(result.text.clone()).font(k.ty.ui).color(k.c.text_base).wrap());
    if too_long {
        let mut why = i18n::display_with(
            "dialog.invite_message.translate.too_long",
            &[("max", &MAX_LENGTH.to_string())],
        );
        if !result.by_model {
            why.push(' ');
            why.push_str(&i18n::display("dialog.invite_message.translate.shorten_needs_llm"));
        }
        block = block.child(text(why).font(k.ty.small).color(k.c.danger.fg).wrap());
    }
    let mut actions = row().w_full().gap(6.0).child(spacer());
    if too_long && result.by_model {
        let owned = source.to_owned();
        actions = actions.child(
            Button::new(i18n::display("dialog.invite_message.translate.shorten"))
                .variant(ButtonVariant::Neutral)
                .disabled(state.busy)
                .on_press(move |s: &mut State| translate::run(s, generation, owned.clone(), true))
                .build(k)
                .key("translate-shorten"),
        );
    }
    let translated = result.text.clone();
    block.child(
        actions
            .child(
                Button::new(i18n::display("common.actions.cancel"))
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |s: &mut State| {
                        if let Some(state) = templates::translation_of(s, generation) {
                            state.result = None;
                        }
                    })
                    .build(k)
                    .key("translate-discard"),
            )
            .child(
                Button::new(i18n::display("dialog.invite_message.translate.use"))
                    .variant(ButtonVariant::Neutral)
                    .disabled(state.busy || too_long)
                    .on_press(move |s: &mut State| {
                        s.features.invites.draft = rune::TextEdit::new(translated.clone());
                        if let Some(list) = templates::list_mut(s, owner) {
                            list.translation.result = None;
                        }
                    })
                    .build(k)
                    .key("translate-use"),
            ),
    )
}

pub(super) fn refresh(k: &Kit, owner: Owner, kind: MessageKind, loading: bool) -> El {
    IconButton::new(&icons::REFRESH_CW)
        .label(i18n::display("common.actions.refresh"))
        .help(i18n::display("common.actions.refresh"))
        .disabled(loading)
        .on_press(move |s: &mut State| templates::load(s, owner, kind))
        .build(k)
        .key("templates-refresh")
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(manager) = &s.features.invites.manage else { return };
    let shown = &manager.list;
    let labels: Vec<String> = MessageKind::ALL.iter().map(|kind| kind.tab_label()).collect();
    let at = MessageKind::ALL.iter().position(|kind| *kind == shown.kind);
    let tabs = SegmentedControl::new(&labels, at)
        .label(i18n::display("dialog.edit_invite_messages.header"))
        .on_pick(|s: &mut State, i, _tx: &mut Tx| {
            if let Some(kind) = MessageKind::ALL.get(i) {
                templates::load(s, Owner::Manager, *kind);
            }
        })
        .build(k);
    let body = list(k, layer, s, shown, Owner::Manager, None, None);
    let loading = shown.load == Load::Loading;
    Dialog::new("invite-messages", i18n::display("dialog.edit_invite_messages.header"))
        .open(true)
        .fit()
        .width(580.0)
        .description(i18n::display("dialog.edit_send_invite_message.description"))
        .child(super::dialog_body(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(tabs)
                        .child(spacer())
                        .child(refresh(k, Owner::Manager, shown.kind, loading)),
                )
                .child(body),
        ))
        .on_close(|s: &mut State| s.features.invites.manage = None)
        .build(k, layer);
}
