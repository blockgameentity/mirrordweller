//! The fields the lock screen and the dialog share: the four-digit code, the
//! account password and the QR recovery.

use rune::{col, row, text, El, TextEdit, Tx};
use rune_kit::{Button, ButtonVariant, Kit, SegmentedControl, Spinner, TextInput};

use super::{actions, recovery, Method, Qr, CODE_LENGTH};
use crate::i18n;
use crate::state::State;

pub(super) type Field = fn(&mut State) -> &mut TextEdit;

/// A label above a control, and what is wrong with it below.
pub(super) fn labelled(
    k: &Kit,
    key: &str,
    label: String,
    control: El,
    error: Option<&String>,
) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(text(label).font(k.ty.small_medium).color(k.c.text_base))
        .child(control)
        .children(error.map(|error| {
            text(error.clone())
                .key(format!("{key}-error"))
                .font(crate::ui::small_print(k))
                .color(k.c.danger.fg)
                .wrap()
                .w_full()
        }))
}

/// A field for the four digits. Anything else typed is dropped.
pub(super) fn digits(
    k: &Kit,
    (key, label): (&str, String),
    value: &TextEdit,
    disabled: bool,
    error: Option<&String>,
    field: Field,
    done: fn(&mut State),
) -> El {
    let mut input = TextInput::new(value)
        .label(label.clone())
        .width(Some(140.0))
        .secure()
        .invalid(error.is_some())
        .disabled(disabled);
    if !disabled {
        input = input
            .on_edit(field)
            .on_change(move |s: &mut State, _tx: &mut Tx| {
                let value = field(s);
                let clean: String = value
                    .text
                    .chars()
                    .filter(char::is_ascii_digit)
                    .take(CODE_LENGTH)
                    .collect();
                if clean != value.text {
                    value.replace_text(clean);
                }
                s.features.lock.errors = Default::default();
                s.features.lock.unlock_error = None;
                done(s);
            })
            .on_submit(move |s: &mut State, _tx| done(s));
    }
    labelled(k, key, label, input.build(k).key(key.to_owned()), error)
}

/// The VRChat account password, which removes the lock.
pub(super) fn account_password(s: &State, k: &Kit, submit: fn(&mut State)) -> El {
    let lock = &s.features.lock;
    let label = i18n::display("privacy_lock.field.account_password");
    let mut input = TextInput::new(&lock.account)
        .label(label.clone())
        .width(None)
        .secure()
        .invalid(lock.errors.account.is_some())
        .disabled(lock.submitting);
    if !lock.submitting {
        input = input
            .on_edit(|s: &mut State| &mut s.features.lock.account)
            .on_change(|s: &mut State, _tx| s.features.lock.errors.account = None)
            .on_submit(move |s: &mut State, _tx| submit(s));
    }
    labelled(
        k,
        "lock-account",
        label,
        input.build(k).key("lock-account").w_full(),
        lock.errors.account.as_ref(),
    )
}

/// The switch between proving who you are by password and by phone.
pub(super) fn methods(k: &Kit, current: Method, disabled: bool) -> El {
    let labels = [
        i18n::display("privacy_lock.recover.method_password"),
        i18n::display("privacy_lock.recover.method_qr"),
    ];
    let control = SegmentedControl::new(&labels, Some(usize::from(current == Method::Qr)))
        .label(i18n::display("privacy_lock.action.forgot"))
        .width(None);
    let control = if disabled {
        control
    } else {
        control.on_pick(|s: &mut State, index, _tx| {
            actions::pick_method(
                s,
                if index == 0 {
                    Method::Password
                } else {
                    Method::Qr
                },
            );
        })
    };
    control.build(k).key("lock-method").w_full()
}

fn line(k: &Kit, value: String) -> El {
    text(value)
        .font(crate::ui::small_print(k))
        .color(k.c.text_muted)
        .wrap()
        .w_full()
}

fn retry(k: &Kit, label: &str) -> El {
    Button::new(i18n::display(label))
        .variant(ButtonVariant::Contrast)
        .on_press(recovery::start_qr)
        .build(k)
        .key("lock-qr-retry")
        .w_full()
}

/// The QR recovery in whatever state it is in.
pub(super) fn qr(s: &State, k: &Kit) -> El {
    let lock = &s.features.lock;
    let mut body = col().w_full().gap(8.0).items_center();
    match &lock.qr {
        Qr::Idle => {
            body = body.child(retry(k, "view.login.qr.button"));
        }
        Qr::Starting => {
            body = body.child(row().h(80.0).center().child(Spinner::new().build(k)));
        }
        Qr::Waiting { url, expires_at } => {
            let now = chrono::Utc::now().timestamp_millis();
            body = body
                .children(crate::features::login::qr_view(
                    url,
                    170.0,
                    i18n::display("device_login.qr_label"),
                ))
                .child(line(
                    k,
                    i18n::display("privacy_lock.recover.qr_description"),
                ))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(Spinner::new().build(k))
                        .child(
                            text(i18n::display("device_login.waiting"))
                                .font(k.ty.small)
                                .color(k.c.text_base),
                        )
                        .child(rune::spacer())
                        .child(
                            text(i18n::display_with(
                                "device_login.expires_in",
                                &[("time", &crate::features::login::remaining(*expires_at, now))],
                            ))
                            .font(k.ty.small)
                            .color(k.c.text_muted),
                        ),
                );
        }
        Qr::Expired => {
            body = body
                .child(line(k, i18n::display("device_login.expired_title")))
                .child(retry(k, "device_login.refresh"));
        }
        Qr::Failed => {
            body = body.child(retry(k, "device_login.retry"));
        }
    }
    body.children(lock.qr_error.clone().map(|error| {
        text(error)
            .key("lock-qr-error")
            .font(crate::ui::small_print(k))
            .color(k.c.danger.fg)
            .wrap()
            .w_full()
    }))
}
