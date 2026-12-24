//! The QR sign-in card (`QrLoginCard`) and the drawing of a code.

use rune::{col, el, row, text, Color, El};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Spinner};

use super::cards::card;
use super::{accounts, qr::encode, session, QrView};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

fn centred(k: &Kit, value: String, strong: bool) -> El {
    let style = if strong { k.ty.ui_medium } else { k.ty.small };
    let color = if strong {
        k.c.text_base
    } else {
        k.c.text_muted
    };
    row()
        .w_full()
        .justify_center()
        .child(text(value).font(style).color(color).wrap())
}

fn wide_button(
    k: &Kit,
    key: &str,
    label: &str,
    variant: ButtonVariant,
    press: fn(&mut State),
) -> El {
    Button::new(i18n::display(label))
        .variant(variant)
        .on_press(press)
        .build(k)
        .key(key.to_owned())
        .w_full()
}

/// Leaves the QR card for the password form.
fn use_password(s: &mut State) {
    session::cancel(s);
    accounts::use_other_account(s);
}

pub(super) fn qr(s: &State, k: &Kit) -> El {
    let state = &s.features.login.qr;
    let mut body = card(k, "login-qr-card")
        .child(
            row().child(
                Button::new(i18n::display("view.login.qr.use_password"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .icon(&icons::ARROW_LEFT)
                    .disabled(*state == QrView::Starting)
                    .on_press(use_password)
                    .build(k)
                    .key("login-qr-back"),
            ),
        )
        .child(centred(k, i18n::display("view.login.qr.title"), true));
    match state {
        QrView::Pending {
            url, expires_at, ..
        } => {
            let code = view(url, 200.0, i18n::display("device_login.qr_label"));
            body = body
                .child(row().w_full().justify_center().children(code))
                .child(centred(
                    k,
                    format!("1. {}", i18n::display("device_login.steps.scan")),
                    false,
                ))
                .child(centred(
                    k,
                    format!("2. {}", i18n::display("device_login.steps.approve")),
                    false,
                ))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(Spinner::new().build(k))
                        .child(
                            text(i18n::display("device_login.waiting"))
                                .font(k.ty.ui)
                                .color(k.c.text_base),
                        )
                        .child(rune::spacer())
                        .child(
                            text(i18n::display_with(
                                "device_login.expires_in",
                                &[(
                                    "time",
                                    &remaining(*expires_at, chrono::Utc::now().timestamp_millis()),
                                )],
                            ))
                            .font(k.ty.small)
                            .color(k.c.text_muted),
                        ),
                )
                .child(
                    text(i18n::display("device_login.no_auto_relogin"))
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .wrap()
                        .w_full(),
                )
                .child(wide_button(
                    k,
                    "login-qr-cancel",
                    "common.actions.cancel",
                    ButtonVariant::Neutral,
                    session::cancel,
                ));
        }
        QrView::Expired => {
            body = body
                .child(centred(
                    k,
                    i18n::display("device_login.expired_title"),
                    true,
                ))
                .child(centred(
                    k,
                    i18n::display("device_login.expired_description"),
                    false,
                ))
                .child(wide_button(
                    k,
                    "login-qr-retry",
                    "device_login.refresh",
                    ButtonVariant::Contrast,
                    accounts::start_qr,
                ));
        }
        QrView::Failed(reason) => {
            body = body
                .child(centred(k, i18n::display("device_login.failed_title"), true))
                .child(centred(k, reason.clone(), false))
                .child(wide_button(
                    k,
                    "login-qr-retry",
                    "device_login.retry",
                    ButtonVariant::Contrast,
                    accounts::start_qr,
                ))
                .child(wide_button(
                    k,
                    "login-qr-password",
                    "view.login.qr.use_password",
                    ButtonVariant::Neutral,
                    use_password,
                ));
        }
        QrView::Starting | QrView::Closed => {
            body = body.child(
                row()
                    .w_full()
                    .h(120.0)
                    .center()
                    .child(Spinner::new().build(k)),
            );
        }
    }
    body
}

/// The code for `value` in a square about `side` points wide. Black on white in
/// both themes, because phones read that.
#[must_use]
pub(crate) fn view(value: &str, side: f32, label: String) -> Option<El> {
    let code = encode(value.as_bytes())?;
    let module = (side / code.size as f32).floor().max(1.0);
    let black = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let white = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    let lines = (0..code.size).map(|y| {
        let mut runs = Vec::new();
        let mut x = 0;
        while x < code.size {
            let dark = code.dark(x, y);
            let start = x;
            while x < code.size && code.dark(x, y) == dark {
                x += 1;
            }
            let run = el().size(module * (x - start) as f32, module);
            runs.push(if dark { run.fill(black) } else { run });
        }
        row().children(runs)
    });
    Some(
        col()
            .key("login-qr-code")
            .role("img")
            .label(label)
            .padding(module * 4.0)
            .radius(8.0)
            .fill(white)
            .children(lines),
    )
}

/// `m:ss` left until `expires_at`, given in Unix milliseconds.
pub(crate) fn remaining(expires_at: i64, now: i64) -> String {
    let seconds = ((expires_at - now).max(0) + 999) / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
