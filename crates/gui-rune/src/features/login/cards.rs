//! The saved accounts and the password form
//! (`SavedAccountsCard`, `LoginFormCard`).

use rune::{col, el, row, text, El, SurfaceFit};
use rune_kit::{
    Button, ButtonVariant, Checkbox, ControlSize, IconButton, IconButtonVariant, Kit, Spinner,
    TextInput,
};
use vrcx_0_application::auth::SavedCredentialSnapshot;

use super::page::open_link;
use super::{accounts, auto, Flow, Step};
use crate::i18n;
use crate::state::State;
use crate::ui::{icons, text_link};

const FORGOT_PASSWORD: &str = "https://vrchat.com/home/password";
const REGISTER: &str = "https://vrchat.com/home/register";

pub(super) fn card(k: &Kit, key: &str) -> El {
    col()
        .key(key.to_owned())
        .w_full()
        .gap(8.0)
        .padding(16.0)
        .radius(12.0)
        .border(1.0, k.c.border_muted)
}

fn heading(k: &Kit, title: String) -> El {
    text(title).font(k.ty.body_medium).color(k.c.text_base)
}

fn face(s: &State, k: &Kit, entry: &SavedCredentialSnapshot, size: f32) -> El {
    let user = &entry.user;
    let url = user
        .icon_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty());
    match url.and_then(|url| s.ui.images.get(&s.backend, url, size)) {
        Some(pixels) => el()
            .size(size, size)
            .radius(size / 2.0)
            .pixels_fit(&pixels, SurfaceFit::Fill),
        None => el()
            .size(size, size)
            .radius(size / 2.0)
            .fill(k.c.surface_raised)
            .center()
            .child(
                text(
                    accounts::display_name(user)
                        .chars()
                        .take(2)
                        .collect::<String>()
                        .to_uppercase(),
                )
                .font(k.ty.small_medium)
                .color(k.c.text_muted),
            ),
    }
}

/// Whether nothing on the page may start a sign-in or change the list.
fn blocked(s: &State) -> bool {
    s.features.login.busy() || s.features.login.deleting
}

fn account_row(s: &State, k: &Kit, entry: &SavedCredentialSnapshot) -> El {
    let user_id = entry.user.id.clone();
    let name = accounts::display_name(&entry.user);
    let handle = entry
        .user
        .username
        .clone()
        .unwrap_or_else(|| user_id.clone());
    let off = blocked(s);
    let signing =
        matches!(&s.features.login.step, Step::Signing { account: Some(id) } if *id == user_id);
    let mut pick = row()
        .key(format!("login-account-{user_id}"))
        .role("button")
        .label(name.clone())
        .grow(1.0)
        .w(0.0)
        .h(52.0)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .focusable(!off)
        .child(face(s, k, entry, 36.0))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(
                    text(name.clone())
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base)
                        .truncate(),
                )
                .child(
                    text(handle)
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .truncate(),
                ),
        )
        .children(signing.then(|| Spinner::new().build(k)))
        .children((!entry.has_login_credentials).then(|| {
            row()
                .gap(4.0)
                .items_center()
                .child(rune::icon(&icons::LOG_IN, 14.0).color(k.c.icon_muted))
                .child(
                    text(i18n::display("view.login.saved_group.requires_login"))
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                )
        }));
    if !off {
        let id = user_id.clone();
        pick = pick.hover_fill(k.c.hover).on_press(move |s: &mut State| {
            auto::cancel_countdown(s);
            accounts::sign_in_saved(s, &id);
        });
    }
    let remove = i18n::display_with(
        "view.login.saved_account_remove.description",
        &[("name", &name)],
    );
    let id = user_id.clone();
    let delete = IconButton::new(&icons::TRASH2)
        .variant(IconButtonVariant::Ghost)
        .label(format!(
            "{} {name}",
            i18n::display("view.login.saved_account_remove.title")
        ))
        .help(remove)
        .disabled(off)
        .on_press(move |s: &mut State| {
            auto::cancel_countdown(s);
            s.features.login.delete_target = Some(id.clone());
        })
        .build(k)
        .key(format!("login-remove-{user_id}"));
    row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(pick)
        .child(delete)
}

fn group_label(k: &Kit, title: &str, hint: &str) -> El {
    col()
        .w_full()
        .px(8.0)
        .pt(4.0)
        .child(
            text(i18n::display(title))
                .font(k.ty.small_medium)
                .color(k.c.text_base),
        )
        .child(
            text(i18n::display(hint))
                .font(crate::ui::small_print(k))
                .color(k.c.text_faint)
                .wrap()
                .w_full(),
        )
}

pub(super) fn saved(s: &State, k: &Kit) -> El {
    let (with, without): (Vec<_>, Vec<_>) = accounts::saved_accounts(s)
        .iter()
        .partition(|entry| entry.has_login_credentials);
    let mut list =
        card(k, "login-saved").child(heading(k, i18n::display("view.login.savedAccounts")));
    if !with.is_empty() && !without.is_empty() {
        list = list.child(group_label(
            k,
            "view.login.saved_group.with_password",
            "view.login.saved_group.with_password_hint",
        ));
    }
    list = list.children(with.iter().map(|entry| account_row(s, k, entry)));
    if !without.is_empty() {
        list = list
            .child(group_label(
                k,
                "view.login.saved_group.without_password",
                "view.login.saved_group.without_password_hint",
            ))
            .children(without.iter().map(|entry| account_row(s, k, entry)));
    }
    list.child(
        Button::new(i18n::display("view.login.useOtherAccount"))
            .variant(ButtonVariant::Neutral)
            .disabled(blocked(s))
            .on_press(accounts::use_other_account)
            .build(k)
            .key("login-other")
            .w_full(),
    )
}

fn field_error(k: &Kit, key: &str, error: Option<&String>) -> Option<El> {
    error.map(|error| {
        text(error.clone())
            .key(key.to_owned())
            .font(crate::ui::small_print(k))
            .color(k.c.danger.fg)
            .wrap()
            .w_full()
    })
}

pub(super) fn form(s: &State, k: &Kit, has_accounts: bool) -> El {
    let login = &s.features.login;
    let form = &login.form;
    let busy = login.busy();
    let signing = matches!(login.flow, Some(Flow::Password(_))) && busy;
    let mut body = card(k, "login-form");
    if has_accounts {
        body = body.child(
            row().child(
                Button::new(i18n::display("view.login.backToSavedAccounts"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .icon(&icons::ARROW_LEFT)
                    .on_press(accounts::back_to_accounts)
                    .build(k)
                    .key("login-back"),
            ),
        );
    }
    let prepared = login
        .prepared
        .as_ref()
        .filter(|prepared| !prepared.expired)
        .and_then(|prepared| accounts::find(s, &prepared.user_id));
    if let Some(entry) = prepared {
        body = body.child(
            row()
                .key("login-prepared")
                .w_full()
                .gap(10.0)
                .padding(8.0)
                .items_center()
                .radius(8.0)
                .fill(k.c.surface_raised)
                .child(face(s, k, entry, 32.0))
                .child(
                    col()
                        .grow(1.0)
                        .w(0.0)
                        .child(
                            text(accounts::display_name(&entry.user))
                                .font(k.ty.ui_medium)
                                .color(k.c.text_base)
                                .truncate(),
                        )
                        .child(
                            text(i18n::display("view.login.passwordless_account_hint"))
                                .font(crate::ui::small_print(k))
                                .color(k.c.text_muted)
                                .wrap(),
                        ),
                ),
        );
    }

    let username = i18n::display("view.login.field.username");
    let password = i18n::display("view.login.field.password");
    let mut user_input = TextInput::new(&form.username)
        .label(username.clone())
        .width(None)
        .invalid(form.username_error.is_some())
        .disabled(busy);
    let mut password_input = TextInput::new(&form.password)
        .label(password.clone())
        .width(None)
        .secure()
        .invalid(form.password_error.is_some())
        .disabled(busy);
    if !busy {
        user_input = user_input
            .on_edit(|s: &mut State| &mut s.features.login.form.username)
            .on_change(|s: &mut State, _tx| {
                auto::cancel_countdown(s);
                s.features.login.form.username_error = None;
            })
            .on_submit(|s: &mut State, _tx| accounts::submit(s));
        password_input = password_input
            .on_edit(|s: &mut State| &mut s.features.login.form.password)
            .on_change(|s: &mut State, _tx| {
                auto::cancel_countdown(s);
                s.features.login.form.password_error = None;
            })
            .on_submit(|s: &mut State, _tx| accounts::submit(s));
    }
    body = body
        .child(text(username).font(k.ty.small_medium).color(k.c.text_base))
        .child(user_input.build(k).key("login-username").w_full())
        .children(field_error(
            k,
            "login-username-error",
            form.username_error.as_ref(),
        ))
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(password).font(k.ty.small_medium).color(k.c.text_base))
                .child(rune::spacer())
                .child(text_link(
                    k,
                    "login-forgot",
                    &i18n::display("view.login.forgotPassword"),
                    |s, tx| {
                        open_link(s, FORGOT_PASSWORD, tx);
                    },
                )),
        )
        .child(password_input.build(k).key("login-password").w_full())
        .children(field_error(
            k,
            "login-password-error",
            form.password_error.as_ref(),
        ))
        .child(
            Checkbox::new(form.save)
                .label(i18n::display("view.login.field.saveCredentials"))
                .description(i18n::display("view.login.field.saveCredentialsHint"))
                .disabled(busy)
                .on_toggle(|s: &mut State| {
                    auto::cancel_countdown(s);
                    s.features.login.form.save = !s.features.login.form.save;
                })
                .build(k)
                .key("login-save"),
        );
    let mut submit = Button::new(i18n::display(if signing {
        "view.login.signingIn"
    } else {
        "view.login.login"
    }))
    .variant(ButtonVariant::Contrast)
    .disabled(busy)
    .on_press(accounts::submit)
    .build(k)
    .key("login-submit")
    .w_full();
    if signing {
        submit = submit.child(Spinner::new().build(k));
    }
    body.child(submit)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(el().grow(1.0).h(1.0).fill(k.c.border_muted))
                .child(
                    text(i18n::display("view.login.or"))
                        .font(k.ty.small)
                        .color(k.c.text_faint),
                )
                .child(el().grow(1.0).h(1.0).fill(k.c.border_muted)),
        )
        .child(
            Button::new(i18n::display("view.login.qr.button"))
                .variant(ButtonVariant::Neutral)
                .icon(&icons::SMARTPHONE)
                .disabled(busy)
                .on_press(accounts::start_qr)
                .build(k)
                .key("login-qr-start")
                .w_full(),
        )
        .child(row().w_full().justify_center().pt(4.0).child(text_link(
            k,
            "login-register",
            &i18n::display("view.login.register"),
            |s, tx| open_link(s, REGISTER, tx),
        )))
}
