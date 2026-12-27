//! The sign-in dialogs: two-factor, proxy and removing an account.

use rune::{col, row, spacer, text, El};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Spinner, Switch, TextInput};
use vrcx_0_application::auth::TwoFactorMethod;

use super::{accounts, data_dialogs as data, session, settings, Challenge, Step};
use crate::i18n;
use crate::state::State;

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    two_factor(s, k, layer);
    proxy(s, k, layer);
    delete_account(s, k, layer);
    data::migration(s, k, layer);
    data::restore(s, k, layer);
}

pub(super) fn button(
    k: &Kit,
    key: &str,
    label: String,
    variant: ButtonVariant,
    off: bool,
    press: impl Fn(&mut State) + 'static,
) -> El {
    Button::new(label)
        .variant(variant)
        .disabled(off)
        .on_press(press)
        .build(k)
        .key(key.to_owned())
}

/// The dialog's buttons, pushed to the right.
pub(super) fn actions(buttons: impl IntoIterator<Item = El>) -> El {
    row()
        .w_full()
        .gap(8.0)
        .pt(12.0)
        .child(spacer())
        .children(buttons)
}

pub(super) fn muted(k: &Kit, value: String) -> El {
    text(value)
        .font(crate::ui::small_print(k))
        .color(k.c.text_muted)
        .wrap()
        .w_full()
}

pub(super) fn cancel_label() -> String {
    i18n::display("common.actions.cancel")
}

fn two_factor(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Step::Challenge(challenge) = &s.features.login.step else {
        return;
    };
    let Challenge { mode, code, busy, error, .. } = &**challenge;
    let (prefix, other) = match mode {
        TwoFactorMethod::EmailOtp => ("prompt.email_otp", "resend"),
        TwoFactorMethod::Otp => ("prompt.otp", "use_totp"),
        _ => ("prompt.totp", "use_otp"),
    };
    let key = |name: &str| i18n::display(&format!("{prefix}.{name}"));
    let mut input = TextInput::new(code)
        .label(key("header"))
        .width(None)
        .invalid(error.is_some())
        .disabled(*busy);
    if !*busy {
        input = input
            .on_edit(|s: &mut State| match &mut s.features.login.step {
                Step::Challenge(challenge) => &mut challenge.code,
                // Unreachable while the field is on screen; typing is dropped.
                _ => &mut s.features.login.form.username,
            })
            .on_submit(|s: &mut State, _tx| session::submit_code(s));
    }
    let empty = code.text.trim().is_empty();
    let body = col()
        .w_full()
        .gap(6.0)
        .child(input.build(k).key("login-code").w_full())
        .children(error.clone().map(|error| {
            text(error)
                .key("login-code-error")
                .font(crate::ui::small_print(k))
                .color(k.c.danger.fg)
                .wrap()
                .w_full()
        }))
        .child(actions([
            button(
                k,
                "login-code-other",
                key(other),
                ButtonVariant::Neutral,
                *busy,
                session::other_method,
            ),
            button(
                k,
                "login-code-cancel",
                cancel_label(),
                ButtonVariant::Neutral,
                false,
                session::cancel,
            ),
            button(
                k,
                "login-code-verify",
                key("verify"),
                ButtonVariant::Contrast,
                *busy || empty,
                session::submit_code,
            ),
        ]));
    Dialog::new("login-two-factor", key("header"))
        .open(true)
        .description(key("description"))
        .width(440.0)
        .fit()
        .click_outside(false)
        .child(crate::ui::dialog_body("login-code-body", body))
        .on_close(session::cancel)
        .build(k, layer);
}

fn close_proxy(s: &mut State) {
    s.features.login.settings.proxy.open = false;
}

fn proxy(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let proxy = &s.features.login.settings.proxy;
    if !proxy.open {
        return;
    }
    let busy = proxy.saving || proxy.testing;
    let address = i18n::display("prompt.proxy_settings.address");
    let enabled = i18n::display("prompt.proxy_settings.enabled");
    let mut input = TextInput::new(&proxy.server)
        .label(address.clone())
        .placeholder("127.0.0.1:7890")
        .width(None)
        .disabled(busy);
    if !busy {
        input = input.on_edit(|s: &mut State| &mut s.features.login.settings.proxy.server);
    }
    let body = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .items_center()
                .child(
                    col()
                        .grow(1.0)
                        .w(0.0)
                        .gap(2.0)
                        .child(text(enabled.clone()).font(k.ty.ui).color(k.c.text_base).wrap())
                        .child(muted(k, i18n::display("prompt.proxy_settings.enabled_description"))),
                )
                .child(
                    Switch::new(proxy.enabled)
                        .label(enabled)
                        .hide_label()
                        .disabled(busy)
                        .on_toggle(|s: &mut State| {
                            let proxy = &mut s.features.login.settings.proxy;
                            proxy.enabled = !proxy.enabled;
                        })
                        .build(k)
                        .key("login-proxy-enabled"),
                ),
        )
        .child(text(address).font(k.ty.small_medium).color(k.c.text_base))
        .child(input.build(k).key("login-proxy-server").w_full())
        .child(muted(
            k,
            i18n::display("prompt.proxy_settings.address_description"),
        ))
        .children(busy.then(|| Spinner::new().build(k)))
        .child(actions([
            button(
                k,
                "login-proxy-test",
                i18n::display("prompt.proxy_settings.test"),
                ButtonVariant::Neutral,
                busy,
                settings::test_proxy,
            ),
            button(
                k,
                "login-proxy-save",
                i18n::display("common.actions.save"),
                ButtonVariant::Neutral,
                busy,
                |s| settings::save_proxy(s, false),
            ),
            button(
                k,
                "login-proxy-restart",
                i18n::display("prompt.proxy_settings.restart"),
                ButtonVariant::Contrast,
                busy,
                |s| settings::save_proxy(s, true),
            ),
        ]));
    Dialog::new("login-proxy", i18n::display("prompt.proxy_settings.header"))
        .open(true)
        .description(i18n::display("prompt.proxy_settings.description"))
        .width(520.0)
        .fit()
        .child(crate::ui::dialog_body("login-proxy-body", body))
        .on_close(close_proxy)
        .build(k, layer);
}

fn close_delete(s: &mut State) {
    if !s.features.login.deleting {
        s.features.login.delete_target = None;
    }
}

fn delete_account(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let login = &s.features.login;
    let Some(user_id) = &login.delete_target else {
        return;
    };
    let name = accounts::find(s, user_id).map_or_else(
        || user_id.clone(),
        |entry| accounts::display_name(&entry.user),
    );
    let label = if login.deleting {
        "view.login.saved_account_remove.removing"
    } else {
        "view.login.saved_account_remove.confirm"
    };
    let body = actions([
        button(
            k,
            "login-delete-cancel",
            cancel_label(),
            ButtonVariant::Neutral,
            login.deleting,
            close_delete,
        ),
        button(
            k,
            "login-delete-confirm",
            i18n::display(label),
            ButtonVariant::Danger,
            login.deleting,
            accounts::delete,
        ),
    ]);
    Dialog::new(
        "login-delete",
        i18n::display("view.login.saved_account_remove.title"),
    )
    .open(true)
    .description(i18n::display_with(
        "view.login.saved_account_remove.description",
        &[("name", &name)],
    ))
    .width(440.0)
    .fit()
    .close_disabled(login.deleting)
    .child(crate::ui::dialog_body("login-delete-body", body))
    .on_close(close_delete)
    .build(k, layer);
}
