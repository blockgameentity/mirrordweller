use super::*;

pub(super) fn account_row(s: &crate::State, p: &Palette, entry: &SavedAccount, switchable: bool) -> El {
    let name = display_name(entry);
    let can_switch = switchable;
    let id = entry.user_id.clone();
    let mut action = text(name.clone())
        .key(format!("login-saved-account-{id}"))
        .role("button")
        .label(name.clone())
        .focusable(true)
        .font(type_::BODY)
        .color(p.theme.text)
        .w_full();
    if can_switch {
        action = action.on_press(move |s: &mut crate::State| {
            // A saved password signs straight in; otherwise the form opens
            // with the account already chosen.
            s.signed_in = true;
            s.route = crate::Route::Feed;
        });
    } else {
        action = action.on_press(move |s: &mut crate::State| {
            s.login_manual = true;
        });
    }
    let mut row_el = row()
        .key(format!("login-saved-account-row-{id}"))
        .w_full()
        .padding(space::S2)
        .items_center()
        .gap(space::S2)
        .radius(radius::SM)
        .fill(p.theme.hover)
        .child(
            el()
                .key(format!("login-saved-avatar-{id}"))
                .size(32.0, 32.0)
                .radius(16.0)
                .center()
                .fill(p.theme.control_off)
                .child(
                    text(fallback_initials(entry))
                        .font(type_::MONO_CAPTION)
                        .color(p.theme.text_secondary),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .child(action)
                .child(label(
                    p,
                    &format!("login-saved-username-{id}"),
                    if entry.username.is_empty() { &id } else { &entry.username },
                )),
        );
    if !can_switch {
        row_el = row_el.child(label(p, &format!("login-saved-needs-login-{id}"), string("view.login.saved_group.requires_login")));
    }
    let removing = s.login_deleting.as_deref() == Some(id.as_str());
    let delete_id = id.clone();
    row_el.child(
        text(if removing {
            string("view.login.saved_account_remove.removing").to_owned()
        } else {
            string("view.login.saved_account_remove.confirm").to_owned()
        })
        .key(format!("login-saved-delete-{id}"))
        .role("button")
        .label(format!("{} {name}", string("view.login.saved_account_remove.title")))
        .focusable(!removing)
        .font(type_::MONO_CAPTION)
        .color(p.theme.text_secondary)
        .on_press(move |s: &mut crate::State| {
            s.saved_accounts.retain(|entry| entry.user_id != delete_id);
            s.login_deleting = None;
        }),
    )
}

pub(super) fn form(s: &crate::State, p: &Palette) -> El {
    let busy = s.login_submitting;
    let mut body = col()
        .key("login-form")
        .w_full()
        .padding(space::S3)
        .gap(space::S2)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border);
    if !s.saved_accounts.is_empty() {
        body = body.child(
            text(string("view.login.backToSavedAccounts").to_owned())
                .key("login-back")
                .role("button")
                .label(string("view.login.backToSavedAccounts").to_owned())
                .focusable(true)
                .font(type_::LABEL)
                .color(p.theme.text_secondary)
                .on_press(|s: &mut crate::State| s.login_manual = false),
        );
    }
    if s.login_prepared_account {
        body = body.child(label(
            p,
            "login-passwordless-hint",
            string("view.login.passwordless_account_hint"),
        ));
    }
    body = body
        .child(label(p, "login-username-label", string("view.login.field.username")))
        .child(if busy {
            el().key("login-username").w_full()
        } else {
            text_input(&s.login_form.username, TextStyle::new(13.0, 400.0))
                .key("login-username")
                .single_line()
                .w_full()
                .padding(space::S1)
                .radius(radius::SM)
                .fill(p.theme.bg)
                .color(p.theme.text)
                .placeholder(string("view.login.field.username").to_owned(), p.theme.text_secondary)
                .on_edit(|s: &mut crate::State| &mut s.login_form.username)
        });
    if !s.login_errors.username.is_empty() {
        body = body.child(
            text(s.login_errors.username.clone())
                .key("login-error-username")
                .font(type_::MONO_CAPTION)
                .color(p.accent),
        );
    }
    body = body
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(label(p, "login-password-label", string("view.login.field.password")))
                .child(link(p, "login-forgot", string("view.login.forgotPassword"))),
        )
        .child(if busy {
            el().key("login-password").w_full()
        } else {
            text_input(&s.login_form.password, TextStyle::new(13.0, 400.0))
                .key("login-password")
                .single_line()
                .secure()
                .w_full()
                .padding(space::S1)
                .radius(radius::SM)
                .fill(p.theme.bg)
                .color(p.theme.text)
                .placeholder(string("view.login.field.password").to_owned(), p.theme.text_secondary)
                .on_edit(|s: &mut crate::State| &mut s.login_form.password)
        });
    if !s.login_errors.password.is_empty() {
        body = body.child(
            text(s.login_errors.password.clone())
                .key("login-error-password")
                .font(type_::MONO_CAPTION)
                .color(p.accent),
        );
    }
    let save_on = s.login_form.save_credentials;
    body = body
        .child(
            row()
                .key("login-save-credentials")
                .role("checkbox")
                .label(string("view.login.field.saveCredentials").to_owned())
                .checked(save_on)
                .focusable(true)
                .items_center()
                .gap(space::S1)
                .on_press(|s: &mut crate::State| {
                    s.login_form.save_credentials = !s.login_form.save_credentials;
                })
                .child(
                    el()
                        .size(14.0, 14.0)
                        .radius(3.0)
                        .fill(if save_on { p.accent } else { p.theme.control_off }),
                )
                .child(label(p, "login-save-credentials-label", string("view.login.field.saveCredentials")))
                .child(label(p, "login-save-credentials-hint", string("view.login.field.saveCredentialsHint"))),
        )
        .child(
            text(
                if busy {
                    string("view.login.signingIn").to_owned()
                } else {
                    string("view.login.login").to_owned()
                },
            )
            .key("login-submit")
            .role("button")
            .label(string("view.login.login").to_owned())
            .focusable(!busy)
            .font(type_::BODY)
            .color(p.theme.text)
            .on_submit(|s: &mut crate::State, _tx: &mut rune::Tx| {
                if s.login_submitting {
                    return;
                }
                s.login_errors = validate(&s.login_form);
                if s.login_errors.is_clean() {
                    s.login_submitting = true;
                    s.signed_in = true;
                    s.route = crate::Route::Feed;
                }
            })
            .on_press(|s: &mut crate::State| {
                if s.login_submitting {
                    return;
                }
                s.login_errors = validate(&s.login_form);
                if s.login_errors.is_clean() {
                    s.login_submitting = true;
                    s.signed_in = true;
                    s.route = crate::Route::Feed;
                }
            }),
        )
        .child(row().key("login-or").w_full().items_center().gap(space::S2).child(
            label(p, "login-or-label", string("view.login.or")),
        ))
        .child(
            text(
                if s.login_qr_open {
                    string("view.login.qr.use_password").to_owned()
                } else {
                    string("view.login.qr.button").to_owned()
                },
            )
            .key("login-qr")
            .role("button")
            .label(string("view.login.qr.button").to_owned())
            .checked(s.login_qr_open)
            .focusable(true)
            .font(type_::LABEL)
            .color(p.theme.text)
            .on_press(|s: &mut crate::State| s.login_qr_open = !s.login_qr_open),
        );
    if s.login_qr_open {
        body = body.child(label(p, "login-qr-title", string("view.login.qr.title")));
    }
    body.child(link(p, "login-register", string("view.login.register")))
}

pub(super) fn explainer(p: &Palette) -> El {
    col()
        .key("login-explainer")
        .w_full()
        .padding(space::S2)
        .gap(2.0)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(label(p, "login-explainer-title", string("view.login.account_explainer.title")))
        .child(label(p, "login-explainer-data", string("view.login.account_explainer.account_data")))
        .child(label(p, "login-explainer-password", string("view.login.account_explainer.password_destination")))
        .child(label(p, "login-explainer-storage", string("view.login.account_explainer.local_storage")))
        .child(label(p, "login-explainer-source", string("view.login.account_explainer.open_source")))
}

pub(super) fn footer(p: &Palette) -> El {
    col()
        .key("login-footer")
        .w_full()
        .padding(space::S2)
        .gap(2.0)
        .center()
        .child(
            row()
                .gap(space::S2)
                .child(link(p, "login-github", "GitHub"))
                .child(label(p, "login-footer-divider", "|"))
                .child(link(p, "login-discord", "Discord")),
        )
        .child(label(p, "login-unofficial", string("view.login.unofficial")))
}

#[cfg(test)]
#[path = "login_tests.rs"]
mod tests;
