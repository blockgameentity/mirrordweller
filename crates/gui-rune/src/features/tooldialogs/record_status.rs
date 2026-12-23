//! A connected recorder: its health, its login, its records and its webhook.

use chrono::{Local, TimeZone};
use rune::{El, col, el, row, spacer, text};
use rune_kit::{ButtonVariant, Kit, SegmentedControl, Spinner};

use super::frame::{self, button, button_if, heading, note, warning, with, words};
use super::record::Record;
use super::record_actions;
use super::record_login;
use super::record_model::{self as model, Level, Status};
use super::record_view::input;
use crate::bytes::format_bytes;
use crate::state::State;
use crate::ui::icons;

fn when(seconds: Option<i64>) -> String {
    seconds
        .and_then(|seconds| Local.timestamp_opt(seconds, 0).single())
        .map_or_else(|| "-".to_owned(), |at| at.format("%Y-%m-%d %H:%M").to_string())
}


fn stat(k: &Kit, label: &str, value: String, alarming: bool) -> El {
    let color = if alarming { k.c.warning.fg } else { k.c.text_base };
    row()
        .w_full()
        .gap(16.0)
        .child(note(k, label.to_owned()).grow(1.0).shrink().w(0.0))
        .child(text(value).font(k.ty.small).color(color))
}

fn connection(s: &State, k: &Kit) -> El {
    let data = &s.features.tooldialogs.record;
    let mut about = col().grow(1.0).shrink().w(0.0).gap(3.0).child(
        row()
            .gap(8.0)
            .items_center()
            .child(
                text(data.settings.address.clone().unwrap_or_default())
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base),
            )
            .children(data.probe.connected().map(|status| {
                text(format!("v{}", status.logger_version)).font(k.ty.small).color(k.c.text_faint)
            })),
    );
    if let Some((level, key)) = model::health(&data.probe, s.store.me()) {
        let color = match level {
            Level::Ok => crate::ui::status_color("active"),
            Level::Warning => crate::ui::status_color("ask me"),
            Level::Error => crate::ui::status_color("busy"),
        };
        about = about.child(
            row()
                .gap(6.0)
                .items_center()
                .child(el().size(8.0, 8.0).radius(4.0).fill(color))
                .child(note(k, words(key))),
        );
    }
    if matches!(data.probe.state.as_str(), "unreachable" | "badResponse") {
        about = about.child(note(k, data.probe.message.clone()));
    }
    row().w_full().gap(12.0).items_center().child(about).child(button_if(
        k,
        "record-disconnect",
        &words("offline_record.disconnect"),
        ButtonVariant::Ghost,
        !data.busy,
        record_actions::ask_disconnect,
    ))
}

fn login(s: &State, k: &Kit, layer: &mut Vec<El>, status: &Status) -> Vec<El> {
    let data = &s.features.tooldialogs.record;
    let account = status.account_id.clone().unwrap_or_default();
    let mine = !account.is_empty() && account == s.store.me();
    let name = if mine {
        s.store.session.as_ref().map(|session| session.display_name.clone()).unwrap_or_default()
    } else {
        String::new()
    };
    let shown = if !name.is_empty() {
        name.clone()
    } else if account.is_empty() {
        "-".to_owned()
    } else {
        account.clone()
    };
    let mut who = col()
        .grow(1.0)
        .shrink()
        .w(0.0)
        .gap(2.0)
        .child(text(shown).font(k.ty.ui_medium).color(k.c.text_base).truncate());
    if !name.is_empty() {
        who = who.child(note(k, account));
    }
    let mut body = vec![
        heading(k, words("offline_record.vrchat_login")),
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(who)
            .child(button_if(
                k,
                "record-relogin",
                &words("offline_record.relogin"),
                ButtonVariant::Neutral,
                !data.busy,
                |s, _tx| {
                    let data = &mut s.features.tooldialogs.record;
                    data.relogin = !data.relogin;
                },
            ))
            .child(button_if(
                k,
                "record-sign-out",
                &words("offline_record.sign_out"),
                ButtonVariant::Danger,
                !data.busy,
                record_actions::ask_sign_out,
            )),
    ];
    if let Some(error) = &status.last_error {
        body.push(note(k, with("offline_record.last_error", &[("reason", error)])));
    }
    if data.relogin {
        body.extend(record_login::form(s, k, layer, &status.session));
    }
    body
}

fn records(k: &Kit, data: &Record, status: &Status) -> Vec<El> {
    let range = match (status.oldest_unsynced_at, status.newest_unsynced_at) {
        (Some(from), Some(to)) => format!("{} - {}", when(Some(from)), when(Some(to))),
        _ => "-".to_owned(),
    };
    let mut body = vec![
        heading(k, words("offline_record.records")),
        stat(
            k,
            &words("offline_record.uptime"),
            crate::i18n::duration::text((status.server_time - status.started_at).saturating_mul(1000)),
            false,
        ),
        stat(
            k,
            &words("offline_record.unsynced_frames"),
            status.unsynced_frames.to_string(),
            false,
        ),
        stat(k, &words("offline_record.unsynced_range"), range, false),
        stat(
            k,
            &words("offline_record.database_size"),
            format_bytes(status.database_bytes as f64),
            false,
        ),
    ];
    if let Some(free) = status.available_bytes {
        body.push(stat(
            k,
            &words("offline_record.available_space"),
            format_bytes(free as f64),
            false,
        ));
    }
    body.push(stat(k, &words("offline_record.last_pull"), when(status.last_pull_at), false));
    if data.history.total > 0 {
        body.push(stat(
            k,
            &words("offline_record.backfill_total"),
            data.history.total.to_string(),
            false,
        ));
        body.extend(data.history.recent.iter().map(|record| {
            let count = record.inserted.to_string();
            stat(
                k,
                &when(Some(record.at)),
                with("offline_record.backfill_record", &[("count", &count)]),
                false,
            )
        }));
    }
    for (count, key) in [
        (status.dropped_unsynced_frames, "offline_record.dropped_unsynced"),
        (status.dropped_after_password_change, "offline_record.dropped_after_password_change"),
    ] {
        if count > 0 {
            body.push(stat(k, &words(key), count.to_string(), true));
        }
    }
    if let Some(error) = &status.storage_error {
        body.push(warning(k, with("offline_record.storage_error", &[("reason", error)])));
    }
    let mut bar = row().w_full().gap(8.0).items_center().child(spacer());
    if data.syncing.is_some() {
        bar = bar.child(Spinner::new().build(k));
    }
    body.push(bar.child(button_if(
        k,
        "record-sync",
        &words("offline_record.sync_now"),
        ButtonVariant::Neutral,
        !data.busy && data.syncing.is_none() && status.unsynced_frames > 0,
        record_actions::sync_now,
    )));
    body
}

fn webhook(k: &Kit, data: &Record, status: &Status) -> Vec<El> {
    let events: Vec<String> = [
        "login_stopped",
        "two_factor",
        "storage_failed",
        "recovered",
        "records_dropped",
    ]
    .iter()
    .map(|name| format!("\u{2022} {}", words(&format!("offline_record.webhook_events.{name}"))))
    .collect();
    let about = match status.last_webhook_at {
        Some(at) if status.webhook_configured => with(
            "offline_record.webhook_last_sent",
            &[
                ("date", &when(Some(at))),
                (
                    "result",
                    &words(if status.last_webhook_ok == Some(false) {
                        "offline_record.webhook_result_failed"
                    } else {
                        "offline_record.webhook_result_ok"
                    }),
                ),
            ],
        ),
        _ => words("offline_record.webhook_description"),
    };
    let title = words("offline_record.webhook_events.title");
    let open = data.events_open;
    let fold = row()
        .key("record-webhook-events")
        .role("button")
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            rune::icon(if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT }, 14.0)
                .color(k.c.icon_faint),
        )
        .child(note(k, title).grow(1.0).shrink().w(0.0))
        .on_press(|s: &mut State| {
            let data = &mut s.features.tooldialogs.record;
            data.events_open = !data.events_open;
        });
    let mut body = vec![heading(k, words("offline_record.webhook")), note(k, about), fold];
    if open {
        body.push(note(k, events.join("\n")));
    }
    let formats = ["Discord".to_owned(), words("offline_record.webhook_format_text")];
    if data.editing_webhook || !status.webhook_configured {
        let text_format = data.webhook_format == "text";
        body.push(
            SegmentedControl::new(&formats, Some(usize::from(text_format)))
                .on_pick(|s: &mut State, index, _tx| {
                    s.features.tooldialogs.record.webhook_format =
                        if index == 1 { "text" } else { "discord" }.to_owned();
                })
                .build(k)
                .key("record-webhook-format"),
        );
        body.push(input(
            k,
            "record-webhook-url",
            &words("offline_record.webhook_url"),
            &data.webhook_url,
            |data| &mut data.webhook_url,
            false,
            |s, _tx| record_actions::save_webhook(s, false),
        ));
        let mut actions = Vec::new();
        if status.webhook_configured {
            actions.push(button(
                k,
                "record-webhook-cancel",
                &words("common.actions.cancel"),
                ButtonVariant::Ghost,
                |s, _tx| {
                    let data = &mut s.features.tooldialogs.record;
                    data.editing_webhook = false;
                    data.webhook_url = rune::TextEdit::default();
                },
            ));
        }
        actions.push(button_if(
            k,
            "record-webhook-save",
            &words("common.actions.save"),
            ButtonVariant::Neutral,
            !data.busy && !data.webhook_url.text.trim().is_empty(),
            |s, _tx| record_actions::save_webhook(s, false),
        ));
        body.push(frame::actions(actions));
        return body;
    }
    let format = status.webhook_format.clone().unwrap_or_else(|| "discord".into());
    let label = if format == "text" { formats[1].clone() } else { formats[0].clone() };
    body.push(stat(k, &label, status.webhook_target.clone().unwrap_or_default(), false));
    body.push(frame::actions([
        button_if(
            k,
            "record-webhook-change",
            &words("offline_record.webhook_change"),
            ButtonVariant::Neutral,
            !data.busy,
            move |s, _tx| {
                let data = &mut s.features.tooldialogs.record;
                data.webhook_format.clone_from(&format);
                data.editing_webhook = true;
            },
        ),
        button_if(
            k,
            "record-webhook-test",
            &words("offline_record.webhook_test"),
            ButtonVariant::Neutral,
            !data.busy,
            record_actions::test_webhook,
        ),
        button_if(
            k,
            "record-webhook-remove",
            &words("offline_record.webhook_remove"),
            ButtonVariant::Ghost,
            !data.busy,
            |s, _tx| record_actions::save_webhook(s, true),
        ),
    ]));
    body
}

pub(super) fn panel(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let data = &s.features.tooldialogs.record;
    let mut body = vec![connection(s, k)];
    if let Some(status) = data.probe.connected() {
        body.extend(login(s, k, layer, status));
        body.extend(records(k, data, status));
        body.extend(webhook(k, data, status));
    }
    body
}
