//! Signing the recorder in to VRChat: password, two-factor or a phone's scan.

use rune::{El, col, row, text};
use rune_kit::{ButtonVariant, Checkbox, Kit, SegmentedControl, Spinner};

use super::frame::{self, button_if, note, warning, with, words};
use super::record::Record;
use super::record_actions;
use super::record_model::{DeviceLogin, Session, Status};
use super::record_view::input;
use crate::state::State;

const DEVICE_LOGIN_PROTOCOL: u32 = 2;

fn risk(k: &Kit, data: &Record) -> El {
    let accept = words("offline_record.risk_ack");
    col()
        .w_full()
        .gap(6.0)
        .padding(10.0)
        .radius(8.0)
        .fill(k.c.surface_raised)
        .child(text(words("offline_record.risk_title")).font(k.ty.ui_medium).color(k.c.warning.fg))
        .child(note(k, words("offline_record.risk_description")))
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    Checkbox::new(data.acknowledged)
                        .label(accept.clone())
                        .hide_label()
                        .on_toggle(|s: &mut State| {
                            let data = &mut s.features.tooldialogs.record;
                            data.acknowledged = !data.acknowledged;
                        })
                        .build(k)
                        .key("record-risk"),
                )
                .child(text(accept).font(k.ty.ui).color(k.c.text_base)),
        )
}

fn credentials(s: &State, k: &Kit) -> Vec<El> {
    let data = &s.features.tooldialogs.record;
    let ready = !data.busy && data.acknowledged;
    let save = words("offline_record.save_password");
    let mut body = vec![frame::line(
        k,
        &save,
        Some(&words("offline_record.save_password_description")),
        frame::switch(k, "record-save-password", &save, data.save_password, ready, |s, _tx| {
            let data = &mut s.features.tooldialogs.record;
            data.save_password = !data.save_password;
        }),
    )];
    if data.settings.saved_credentials_available {
        body.push(frame::actions([button_if(
            k,
            "record-push-saved",
            &words("offline_record.push_saved_credentials"),
            ButtonVariant::Contrast,
            ready,
            record_actions::push_saved,
        )]));
        return body;
    }
    body.push(input(
        k,
        "record-username",
        &words("offline_record.vrchat_username"),
        &data.username,
        |data| &mut data.username,
        false,
        record_actions::push_credentials,
    ));
    body.push(input(
        k,
        "record-vrc-password",
        &words("offline_record.vrchat_password"),
        &data.vrc_password,
        |data| &mut data.vrc_password,
        true,
        record_actions::push_credentials,
    ));
    body.push(frame::actions([button_if(
        k,
        "record-push",
        &words("offline_record.push_credentials"),
        ButtonVariant::Contrast,
        ready && !data.username.text.trim().is_empty() && !data.vrc_password.text.is_empty(),
        record_actions::push_credentials,
    )]));
    body
}

fn two_factor(s: &State, k: &Kit, layer: &mut Vec<El>, methods: &[String]) -> Vec<El> {
    let data = &s.features.tooldialogs.record;
    let mut body = vec![note(k, words("offline_record.two_factor_description"))];
    if methods.len() > 1 {
        let items = methods
            .iter()
            .map(|method| {
                let key = format!("offline_record.two_factor_method.{method}");
                let shown = words(&key);
                (method.clone(), if shown == key { method.clone() } else { shown })
            })
            .collect();
        body.push(frame::select(
            s,
            k,
            layer,
            "record-method",
            &words("offline_record.two_factor_code"),
            220.0,
            items,
            &data.method,
            |s, method, _tx| s.features.tooldialogs.record.method = method,
        ));
    }
    body.push(input(
        k,
        "record-code",
        &words("offline_record.two_factor_code"),
        &data.code,
        |data| &mut data.code,
        false,
        record_actions::submit_code,
    ));
    body.push(frame::actions([button_if(
        k,
        "record-verify",
        &words("offline_record.verify"),
        ButtonVariant::Contrast,
        !data.busy && data.acknowledged && !data.code.text.trim().is_empty(),
        record_actions::submit_code,
    )]));
    body
}

fn phone(s: &State, k: &Kit, login: Option<&DeviceLogin>) -> Vec<El> {
    let data = &s.features.tooldialogs.record;
    let state = login.map_or("", |login| login.state.as_str());
    if let Some(login) = login.filter(|login| login.state == "waiting") {
        let code = crate::features::login::qr_view(
            &login.verification_url,
            180.0,
            words("device_login.qr_label"),
        );
        let now = chrono::Utc::now().timestamp_millis();
        let left = crate::features::login::remaining(login.expires_at, now);
        let steps = col()
            .grow(1.0)
            .shrink()
            .w(0.0)
            .gap(6.0)
            .child(note(k, format!("1. {}", words("device_login.steps.scan"))))
            .child(note(k, format!("2. {}", words("device_login.steps.approve"))))
            .child(note(k, words("offline_record.qr_description")))
            .child(
                row()
                    .gap(8.0)
                    .items_center()
                    .child(Spinner::new().build(k))
                    .child(note(k, words("device_login.waiting"))),
            )
            .child(note(k, with("device_login.expires_in", &[("time", &left)])));
        return vec![
            row().w_full().gap(16.0).items_center().children(code).child(steps),
            note(k, words("offline_record.qr_no_auto_relogin")),
            frame::actions([button_if(
                k,
                "record-qr-cancel",
                &words("offline_record.qr_cancel"),
                ButtonVariant::Ghost,
                !data.busy,
                record_actions::cancel_qr,
            )]),
        ];
    }
    let mut body = Vec::new();
    if state == "expired" {
        body.push(note(k, words("device_login.expired_title")));
    }
    if let Some(login) = login.filter(|login| login.state == "failed") {
        body.push(warning(
            k,
            with("offline_record.login_failed_reason", &[("reason", &login.reason)]),
        ));
    }
    body.push(note(k, words("offline_record.qr_no_auto_relogin")));
    body.push(frame::actions([button_if(
        k,
        "record-qr-start",
        &words(if login.is_some() { "device_login.refresh" } else { "offline_record.qr_start" }),
        ButtonVariant::Contrast,
        !data.busy && data.acknowledged,
        record_actions::start_qr,
    )]));
    body
}

pub(super) fn form(s: &State, k: &Kit, layer: &mut Vec<El>, session: &Session) -> Vec<El> {
    let data = &s.features.tooldialogs.record;
    let status: Option<&Status> = data.probe.connected();
    let phones = status.is_some_and(|status| status.protocol_version >= DEVICE_LOGIN_PROTOCOL);
    let mut body = vec![risk(k, data)];
    if session.state == "loginFailed" {
        body.push(warning(
            k,
            with("offline_record.login_failed_reason", &[("reason", &session.reason)]),
        ));
    }
    if session.state == "awaitingTwoFactor" {
        body.extend(two_factor(s, k, layer, &session.methods));
    } else if phones {
        let labels = [
            words("offline_record.login_method_password"),
            words("offline_record.login_method_qr"),
        ];
        body.push(
            SegmentedControl::new(&labels, Some(usize::from(data.qr)))
                .width(None)
                .on_pick(|s: &mut State, index, _tx| s.features.tooldialogs.record.qr = index == 1)
                .build(k)
                .key("record-login-method"),
        );
        if data.qr {
            body.extend(phone(s, k, status.and_then(|status| status.device_login.as_ref())));
        } else {
            body.extend(credentials(s, k));
        }
    } else {
        body.extend(credentials(s, k));
        body.push(note(k, words("offline_record.qr_requires_update")));
    }
    body
}
