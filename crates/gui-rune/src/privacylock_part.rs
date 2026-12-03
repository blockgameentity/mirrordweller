use super::*;

/// The locked overlay: the account, the unlock form and the two escape hatches.
#[must_use]
pub fn overlay(s: &crate::State, p: &Palette) -> El {
    let lock = &s.privacy_lock;
    let mut panel = col()
        .key("privacy-lock-overlay")
        .w(320.0)
        .padding(space::S3)
        .gap(space::S2)
        .items_center()
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            el()
                .key("privacy-lock-avatar")
                .size(64.0, 64.0)
                .radius(32.0)
                .fill(p.theme.control_off),
        )
        .child(
            text(crate::i18n::display("privacy_lock.locked_title"))
                .key("privacy-lock-title")
                .font(type_::TITLE)
                .color(p.theme.text),
        );
    panel = match lock.phase {
        Phase::Locked => panel.child(unlock_form(s, p)),
        // A pending phase is still checking the code; the spinner is the row.
        _ => panel.child(
            el()
                .key("privacy-lock-pending")
                .size(20.0, 20.0)
                .radius(10.0)
                .fill(p.theme.control_off),
        ),
    };
    panel = panel.child(
        row()
            .w_full()
            .justify_center()
            .gap(space::S2)
            .child(action(
                p,
                "privacy-lock-background",
                "privacy_lock.action.background_mode",
                !lock.submitting,
            ))
            .child(action(
                p,
                "privacy-lock-logout",
                "privacy_lock.action.logout",
                !lock.submitting,
            )),
    );
    if let Some(error) = &lock.errors.account {
        panel = panel.child(
            text(error.clone())
                .key("privacy-lock-action-error")
                .font(type_::MONO_CAPTION)
                .color(p.accent),
        );
    }
    panel
}

/// The password dialog: set, change or clear the code.
#[must_use]
pub fn dialog(s: &crate::State, p: &Palette) -> El {
    let lock = &s.privacy_lock;
    let view = lock.active_view();
    let (title, description, submit) = view.copy();
    let mut body = col()
        .key("privacy-lock-dialog")
        .w(400.0)
        .padding(space::S3)
        .gap(space::S2)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            text(title.to_owned())
                .key("privacy-lock-dialog-title")
                .font(type_::TITLE)
                .color(p.theme.text),
        )
        .child(label(p, "privacy-lock-dialog-description", description));
    if view == View::Clear {
        // Clearing needs the account password, or a QR login where none is
        // saved.
        if lock.has_saved_account_password && !lock.clear_with_qr {
            body = body
                .child(label(
                    p,
                    "privacy-lock-account-label",
                    "privacy_lock.field.account_password",
                ))
                .child(
                    text_input(&lock.form.account, TextStyle::new(13.0, 400.0))
                        .key("privacy-lock-account-password")
                        .label(crate::i18n::display("privacy_lock.field.account_password"))
                        .single_line()
                        .secure()
                        .w_full()
                        .padding(space::S1)
                        .radius(radius::SM)
                        .fill(p.theme.bg)
                        .color(p.theme.text)
                        .on_edit(|s: &mut crate::State| &mut s.privacy_lock.form.account),
                );
        } else {
            body = body.child(label(
                p,
                "privacy-lock-qr",
                "privacy_lock.recover.method_qr",
            ));
        }
        if let Some(error) = &lock.errors.account {
            body = body.child(
                text(error.clone())
                    .key("privacy-lock-dialog-account-error")
                    .font(type_::MONO_CAPTION)
                    .color(p.accent),
            );
        }
    } else {
        if view == View::Change {
            body = body
                .child(label(
                    p,
                    "privacy-lock-current-label",
                    "privacy_lock.field.current_password",
                ))
                .child(
                    text_input(&lock.form.current, TextStyle::new(16.0, 400.0))
                        .key("privacy-lock-current-password")
                        .label(crate::i18n::display("privacy_lock.field.current_password"))
                        .single_line()
                        .secure()
                        .w_full()
                        .padding(space::S1)
                        .radius(radius::SM)
                        .fill(p.theme.bg)
                        .color(p.theme.text)
                        .on_edit(|s: &mut crate::State| &mut s.privacy_lock.form.current),
                );
            if let Some(error) = &lock.errors.current {
                body = body.child(
                    text(error.clone())
                        .key("privacy-lock-current-error")
                        .font(type_::MONO_CAPTION)
                        .color(p.accent),
                );
            }
        }
        body = body
            .child(label(p, "privacy-lock-new-label", crate::i18n::label("privacy_lock.field.new_password")))
            .child(
                text_input(&lock.form.next, TextStyle::new(16.0, 400.0))
                    .key("privacy-lock-new-password")
                    .label(crate::i18n::display("privacy_lock.field.new_password"))
                    .single_line()
                    .secure()
                    .w_full()
                    .padding(space::S1)
                    .radius(radius::SM)
                    .fill(p.theme.bg)
                    .color(p.theme.text)
                    .on_edit(|s: &mut crate::State| &mut s.privacy_lock.form.next),
            );
        if let Some(error) = &lock.errors.next {
            body = body.child(
                text(error.clone())
                    .key("privacy-lock-new-error")
                    .font(type_::MONO_CAPTION)
                    .color(p.accent),
            );
        }
        body = body
            .child(label(
                p,
                "privacy-lock-confirm-label",
                "privacy_lock.field.confirm_password",
            ))
            .child(
                text_input(&lock.form.confirm, TextStyle::new(16.0, 400.0))
                    .key("privacy-lock-confirm-password")
                    .label(crate::i18n::display("privacy_lock.field.confirm_password"))
                    .single_line()
                    .secure()
                    .w_full()
                    .padding(space::S1)
                    .radius(radius::SM)
                    .fill(p.theme.bg)
                    .color(p.theme.text)
                    .on_edit(|s: &mut crate::State| &mut s.privacy_lock.form.confirm),
            );
        if let Some(error) = &lock.errors.confirm {
            body = body.child(
                text(error.clone())
                    .key("privacy-lock-confirm-error")
                    .font(type_::MONO_CAPTION)
                    .color(p.accent),
            );
        }
    }
    if let Some(error) = &lock.errors.form {
        body = body.child(
            text(error.clone())
                .key("privacy-lock-form-error")
                .font(type_::MONO_CAPTION)
                .color(p.accent),
        );
    }
    if view == View::Change {
        body = body.child(
            action(p, "privacy-lock-clear-link", "privacy_lock.action.clear_link", !lock.submitting)
                .on_press(|s: &mut crate::State| s.privacy_lock.open_clear()),
        );
    }
    if view == View::Clear {
        body = body.child(
            action(p, "privacy-lock-back", "privacy_lock.action.back", !lock.submitting)
                .on_press(|s: &mut crate::State| {
                    s.privacy_lock.view = Some(View::Change);
                    s.privacy_lock.errors = Errors::default();
                }),
        );
    }
    body = body.child(
        row()
            .w_full()
            .justify_between()
            .gap(space::S2)
            .child(action(p, "privacy-lock-cancel", "Cancel", !lock.submitting).on_press(
                |s: &mut crate::State| s.privacy_lock.close(),
            ))
            .child(if show_submit(view, lock.has_saved_account_password) {
                action(p, "privacy-lock-submit", submit, !lock.submitting).on_press(
                    move |s: &mut crate::State| {
                        let view = s.privacy_lock.active_view();
                        if view == View::Clear {
                            let outcome = s.privacy_lock.saved(View::Clear);
                            let _ = outcome;
                            return;
                        }
                        let errors = validate_new_password(&s.privacy_lock.form, view);
                        if !errors.is_clean() {
                            s.privacy_lock.errors = errors;
                            return;
                        }
                        s.privacy_lock.saved(view);
                    },
                )
            } else {
                el().key("privacy-lock-submit")
            }),
    );
    body
}

#[cfg(test)]
#[path = "privacylock_tests.rs"]
mod tests;
