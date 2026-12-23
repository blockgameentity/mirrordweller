//! The offline record dialog: its introduction and the four steps of setting up.

use rune::{El, TextEdit, Tx, col, el, row, text};
use rune_kit::{ButtonVariant, Kit, TextInput};

use super::frame::{self, Frame, button, button_if, note, warning, with, words};
use super::record::Record;
use super::record_actions;
use super::record_model::{self as model, SETUP_STEPS};
use super::{record_login, record_status};
use crate::state::State;
use crate::store::Load;

/// The edit behind a field of this dialog.
pub(super) fn edit(
    pick: fn(&mut Record) -> &mut TextEdit,
) -> impl Fn(&mut State) -> &mut TextEdit + 'static {
    move |s| pick(&mut s.features.tooldialogs.record)
}

pub(super) fn input(
    k: &Kit,
    key: &str,
    label: &str,
    value: &TextEdit,
    pick: fn(&mut Record) -> &mut TextEdit,
    hidden: bool,
    submit: fn(&mut State, &mut Tx),
) -> El {
    let mut field = TextInput::new(value)
        .label(label.to_owned())
        .width(None)
        .on_edit(edit(pick))
        .on_submit(submit);
    if hidden {
        field = field.secure();
    }
    frame::field(k, label, field.build(k).key(key.to_owned()))
}

fn progress(k: &Kit, step: u8) -> El {
    let label = with(
        "offline_record.setup.progress",
        &[("current", &step.to_string()), ("total", &SETUP_STEPS.to_string())],
    );
    col().w_full().gap(6.0).child(note(k, label)).child(row().w_full().gap(6.0).children(
        (0..SETUP_STEPS).map(|index| {
            el().grow(1.0).h(4.0).radius(2.0).fill(if index < step {
                k.c.bg_accent
            } else {
                k.c.surface_raised
            })
        }),
    ))
}

fn step_head(k: &Kit, title: &str, detail: &str) -> Vec<El> {
    vec![
        text(words(title)).font(k.ty.body_medium).color(k.c.text_base),
        note(k, words(detail)),
    ]
}

fn open_backup(s: &mut State, tx: &mut Tx) {
    super::close(s);
    crate::features::maintenance::open(s, "profile-backup", tx);
}

fn wizard(s: &State, k: &Kit, layer: &mut Vec<El>, step: u8) -> Vec<El> {
    let data = &s.features.tooldialogs.record;
    let step = if step == 2 && data.entering_password { 3 } else { step };
    let mut body = vec![progress(k, step)];
    match step {
        1 => {
            body.extend(step_head(
                k,
                "offline_record.setup.backup_title",
                "offline_record.setup.backup_description",
            ));
            body.push(frame::actions([button(
                k,
                "record-open-backup",
                &words("offline_record.open_backup"),
                ButtonVariant::Contrast,
                open_backup,
            )]));
        }
        2 => {
            body.extend(step_head(
                k,
                "offline_record.setup.address_title",
                "offline_record.setup.address_description",
            ));
            body.push(input(
                k,
                "record-address",
                &words("offline_record.address"),
                &data.address,
                |data| &mut data.address,
                false,
                |s, _tx| next(s),
            ));
            body.push(note(k, "http://192.168.1.10:8787"));
            body.push(frame::actions([button_if(
                k,
                "record-next",
                &words("offline_record.next"),
                ButtonVariant::Contrast,
                !data.address.text.trim().is_empty(),
                |s, _tx| next(s),
            )]));
        }
        3 => {
            body.extend(step_head(
                k,
                "offline_record.setup.password_title",
                "offline_record.setup.password_description",
            ));
            body.push(input(
                k,
                "record-password",
                &words("offline_record.password"),
                &data.password,
                |data| &mut data.password,
                true,
                record_actions::connect,
            ));
            if !data.connect_error.is_empty() {
                body.push(warning(k, data.connect_error.clone()));
            }
            body.push(frame::actions([
                button_if(
                    k,
                    "record-back",
                    &words("offline_record.back"),
                    ButtonVariant::Ghost,
                    !data.busy,
                    |s, _tx| s.features.tooldialogs.record.entering_password = false,
                ),
                button_if(
                    k,
                    "record-connect",
                    &words("offline_record.connect"),
                    ButtonVariant::Contrast,
                    !data.busy && !data.password.text.is_empty(),
                    record_actions::connect,
                ),
            ]));
        }
        _ => {
            body.extend(step_head(
                k,
                "offline_record.setup.login_title",
                "offline_record.setup.login_description",
            ));
            if let Some(status) = data.probe.connected() {
                body.extend(record_login::form(s, k, layer, &status.session));
            }
            body.push(frame::actions([button_if(
                k,
                "record-cancel-setup",
                &words("offline_record.disconnect"),
                ButtonVariant::Ghost,
                !data.busy,
                record_actions::ask_disconnect,
            )]));
        }
    }
    body
}

fn next(s: &mut State) {
    let data = &mut s.features.tooldialogs.record;
    if !data.address.text.trim().is_empty() {
        data.entering_password = true;
    }
}

fn guide(s: &mut State, tx: &mut Tx) {
    let url = model::guide_url(crate::i18n::language());
    if tx.open_url(&url).is_err() {
        s.ui.toasts.error(words("offline_record.action_failed"));
    }
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.tooldialogs.record;
    let mut body = vec![
        note(
            k,
            format!(
                "\u{2022} {}\n\u{2022} {}",
                words("offline_record.scope_note"),
                words("offline_record.shutdown_note")
            ),
        ),
        row().w_full().child(button(
            k,
            "record-guide",
            &words("offline_record.guide"),
            ButtonVariant::Ghost,
            guide,
        )),
    ];
    match &data.load {
        Load::Failed(error) => {
            body.push(warning(k, error.clone()));
            body.push(frame::retry(k, "record-retry", super::record::load));
        }
        Load::Idle | Load::Loading => body.push(frame::waiting(k, 120.0)),
        Load::Ready => {
            let status = data.probe.connected();
            match model::setup_step(&data.settings, data.backup_ready, status) {
                Some(step) => body.extend(wizard(s, k, layer, step)),
                None => body.extend(record_status::panel(s, k, layer)),
            }
        }
    }
    Frame {
        key: "offline-record",
        title: words("offline_record.header"),
        detail: Some(words("offline_record.dialog_description")),
        width: 620.0,
        body,
        footer: Vec::new(),
    }
    .build(k, layer);
}
