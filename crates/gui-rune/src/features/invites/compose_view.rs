//! The dialog that sends with a template.

use rune::{col, row, spacer, text, El};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Spinner};

use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

use super::compose;
use super::templates::Owner;
use super::templates_view;

fn select(s: &mut State, slot: i32) {
    if let Some(compose) = s.features.invites.compose.as_mut() {
        compose.selected = Some(slot);
        compose.error.clear();
    }
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(state) = &s.features.invites.compose else { return };
    let shown = &state.list;
    let body = templates_view::list(
        k,
        layer,
        s,
        shown,
        Owner::Compose,
        state.selected,
        Some(select),
    );

    let mut footer = row().w_full().gap(8.0).items_center();
    if state.with_image {
        footer = match &state.image {
            Some(path) => {
                let name = path
                    .file_name()
                    .map_or_else(|| "image".to_owned(), |name| name.to_string_lossy().into_owned());
                footer.child(
                    Button::new(name)
                        .help(i18n::display("dialog.invite_message.clear_selected_image"))
                        .variant(ButtonVariant::Neutral)
                        .disabled(state.sending)
                        .on_press(|s: &mut State| {
                            if let Some(compose) = s.features.invites.compose.as_mut() {
                                compose.image = None;
                            }
                        })
                        .build(k)
                        .key("compose-image-clear"),
                )
            }
            None => footer.child(
                Button::new(i18n::display("dialog.invite_message.attach_image"))
                    .variant(ButtonVariant::Neutral)
                    .disabled(state.sending)
                    .on_press_tx(compose::attach)
                    .build(k)
                    .key("compose-image"),
            ),
        };
    }
    footer = footer.child(spacer()).child(templates_view::refresh(
        k,
        Owner::Compose,
        shown.kind,
        shown.load == Load::Loading,
    ));
    if state.sending {
        footer = footer.child(Spinner::new().build(k));
    }
    let action = shown.kind.action();
    let action = match state.selected {
        Some(slot) => format!(
            "{action} · {}",
            i18n::display_with(
                "dialog.invite_message.slot_value",
                &[("value", &slot.to_string())]
            )
        ),
        None => action,
    };
    footer = footer.child(
        Button::new(action)
            .variant(ButtonVariant::Contrast)
            .disabled(state.selected.is_none() || state.sending)
            .on_press_tx(compose::send)
            .build(k)
            .key("compose-send"),
    );

    let target = if state.target.is_empty() {
        String::new()
    } else {
        format!("{} {} · ", i18n::display("dialog.invite_message.label.target"), state.target)
    };
    let description =
        format!("{target}{}", i18n::display("dialog.edit_send_invite_message.description"));
    let mut content = col().w_full().gap(8.0).child(body);
    if !state.error.is_empty() {
        content = content.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(rune::icon(&icons::CIRCLE_ALERT, 14.0).color(k.c.danger.icon))
                .child(text(state.error.clone()).font(k.ty.small).color(k.c.danger.fg).wrap()),
        );
    }
    Dialog::new("invite-compose", shown.kind.title())
        .open(true)
        .fit()
        .width(520.0)
        .description(description)
        .child(super::dialog_body(content.child(footer)))
        .on_close(|s: &mut State| s.features.invites.compose = None)
        .build(k, layer);
}
