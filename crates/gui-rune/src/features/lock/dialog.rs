//! Setting, changing and removing the lock password
//! (`PrivacyLockPasswordDialog.tsx`).

use rune::{col, row, spacer, text, El};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit, Spinner};

use super::{actions, code, Method, View, DIALOG};
use crate::i18n;
use crate::state::State;

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let lock = &s.features.lock;
    // The settings page raises `privacy_lock.open`; others use the name.
    if lock.dialog.is_none() && !s.ui.is_open(DIALOG) && !s.privacy_lock.open {
        return;
    }
    let view = actions::view(s);
    let (title, description, submit) = match view {
        View::Create => ("create_title", "create_description", "set"),
        View::Change => ("change_title", "change_description", "change"),
        View::Clear => ("clear_title", "clear_description", "clear"),
    };
    let saved = actions::has_saved_password(s);
    let method = actions::method(s, if saved { Method::Password } else { Method::Qr });
    let mut body = col().w_full().gap(10.0);
    match view {
        View::Clear => {
            body = body
                .child(code::methods(k, method, lock.submitting))
                .child(match method {
                    Method::Qr => code::qr(s, k),
                    Method::Password if saved => code::account_password(s, k, actions::submit),
                    Method::Password => {
                        text(i18n::display("privacy_lock.recover.password_unavailable"))
                            .font(crate::ui::small_print(k))
                            .color(k.c.text_muted)
                            .wrap()
                            .w_full()
                    }
                });
        }
        View::Create | View::Change => {
            if view == View::Change {
                body = body.child(code::digits(
                    k,
                    ("lock-current", i18n::display("privacy_lock.field.current_password")),
                    &lock.current,
                    lock.submitting,
                    lock.errors.current.as_ref(),
                    |s| &mut s.features.lock.current,
                    |_| {},
                ));
            }
            body = body
                .child(code::digits(
                    k,
                    ("lock-next", i18n::display("privacy_lock.field.new_password")),
                    &lock.next,
                    lock.submitting,
                    lock.errors.next.as_ref(),
                    |s| &mut s.features.lock.next,
                    |_| {},
                ))
                .child(code::digits(
                    k,
                    ("lock-confirm", i18n::display("privacy_lock.field.confirm_password")),
                    &lock.confirm,
                    lock.submitting,
                    lock.errors.confirm.as_ref(),
                    |s| &mut s.features.lock.confirm,
                    |_| {},
                ));
        }
    }
    body = body.children(lock.errors.form.clone().map(|error| {
        text(error)
            .key("lock-form-error")
            .font(crate::ui::small_print(k))
            .color(k.c.danger.fg)
            .wrap()
            .w_full()
    }));
    if view != View::Create {
        let (key, label) = if view == View::Change {
            ("lock-clear-link", "privacy_lock.action.clear_link")
        } else {
            ("lock-dialog-back", "privacy_lock.action.back")
        };
        body = body.child(
            row().w_full().justify_center().child(
                Button::new(i18n::display(label))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .disabled(lock.submitting)
                    .on_press(move |s: &mut State| {
                        let next = if view == View::Change {
                            View::Clear
                        } else {
                            View::Change
                        };
                        actions::show(s, next);
                        if next == View::Clear && !actions::has_saved_password(s) {
                            actions::pick_method(s, Method::Qr);
                        }
                    })
                    .build(k)
                    .key(key),
            ),
        );
    }
    let mut buttons = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(spacer())
        .children(lock.submitting.then(|| Spinner::new().build(k)))
        .child(
            Button::new(i18n::display("common.actions.cancel"))
                .variant(ButtonVariant::Neutral)
                .disabled(lock.submitting)
                .on_press(actions::close_dialog)
                .build(k)
                .key("lock-cancel"),
        );
    if view != View::Clear || (saved && method == Method::Password) {
        let variant = if view == View::Clear {
            ButtonVariant::Danger
        } else {
            ButtonVariant::Contrast
        };
        buttons = buttons.child(
            Button::new(i18n::display(&format!("privacy_lock.action.{submit}")))
                .variant(variant)
                .disabled(lock.submitting)
                .on_press(actions::submit)
                .build(k)
                .key("lock-submit"),
        );
    }
    Dialog::new(
        "lock-dialog",
        i18n::display(&format!("privacy_lock.setup.{title}")),
    )
    .open(true)
    .description(i18n::display(&format!("privacy_lock.setup.{description}")))
    .width(440.0)
    .fit()
    .click_outside(false)
    .close_disabled(lock.submitting)
    .child(crate::ui::dialog_body("lock-dialog-body", body.child(buttons)))
    .on_close(actions::close_dialog)
    .build(k, layer);
}
