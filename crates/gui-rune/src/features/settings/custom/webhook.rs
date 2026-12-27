//! Where notifications are posted, what goes in them and whether it arrives.

use rune::{El, TextEdit, Tx, col, text};
use rune_kit::Kit;
use serde_json::{Value, json};
use vrcx_0_application_activity::notification::{
    NotificationWebhookFormat, WebhookDeliveryChannelSnapshot, WebhookDeliveryRecord,
    WebhookDeliverySnapshot, filter_generic_webhook_payload, parse_webhook_fields,
    webhook_local_time_string,
};

use super::filters::{self, Surface};
use crate::features::settings::{change, rows, text as drafts};
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;
use crate::ui;

const URL: &str = "webhookUrl";
const FIELDS: &[(&str, &str)] = &[
    ("version", "field_option_version"),
    ("event", "field_option_event"),
    ("category", "field_option_category"),
    ("title", "field_option_title"),
    ("message", "field_option_message"),
    ("user", "field_option_user"),
    ("location", "field_option_location"),
    ("locationId", "field_option_location_id"),
    ("worldId", "field_option_world_id"),
    ("worldName", "field_option_world_name"),
    ("timestamp", "field_option_timestamp"),
    ("localTime", "field_option_local_time"),
];

const GENERIC_EXAMPLE: &str = r#"{
  "version": 1,
  "event": "Online",
  "category": "favoriteMovement",
  "title": "Pizza",
  "message": "Pizza is now online",
  "user": { "id": "usr_xxx", "displayName": "Pizza" },
  "location": "The Black Cat public",
  "locationId": "wrld_xxx:123",
  "worldId": "wrld_xxx",
  "worldName": "The Black Cat",
  "timestamp": "2026-06-18T08:30:00Z",
  "localTime": "2026-06-18 17:30:00"
}"#;

const DISCORD_EXAMPLE: &str = r#"{
  "content": null,
  "embeds": [{
    "title": "Pizza is now online",
    "description": "The Black Cat",
    "thumbnail": { "url": "https://api.vrchat.cloud/api/1/file/file_xxx/1/file" },
    "timestamp": "2026-06-18T08:30:00Z"
  }]
}"#;

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub delivery: Option<WebhookDeliverySnapshot>,
    pub loading: bool,
    pub fields_open: bool,
}

fn words(key: &str) -> String {
    i18n::display(&format!("view.settings.notifications.notifications.webhook.{key}"))
}

pub fn sync(s: &mut State) {
    let url = s.features.settings.prefs.str(URL);
    s.features.settings.drafts.insert(URL, TextEdit::new(url));
}

pub fn load(s: &mut State) {
    s.features.settings.custom.webhook.loading = true;
    s.backend.blocking(
        "appWebhookDeliverySnapshotGet",
        |host| Ok::<_, String>(host.webhook_delivery_snapshot()),
        |s, result, _tx| {
            let data = &mut s.features.settings.custom.webhook;
            data.loading = false;
            match result {
                Ok(snapshot) => data.delivery = Some(snapshot),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// The chosen generic fields, in their canonical order; all of them when none are.
#[must_use]
pub fn chosen_fields(stored: &str) -> Vec<&'static str> {
    let stored = stored.trim();
    let listed: Vec<String> = if stored.starts_with('[') {
        serde_json::from_str::<Vec<Value>>(stored)
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.trim().to_owned()))
            .collect()
    } else {
        stored.split(',').map(|s| s.trim().to_owned()).collect()
    };
    let chosen: Vec<&'static str> = FIELDS
        .iter()
        .map(|(field, _)| *field)
        .filter(|field| listed.iter().any(|known| known == field))
        .collect();
    if chosen.is_empty() { FIELDS.iter().map(|(field, _)| *field).collect() } else { chosen }
}

fn toggle_field(s: &mut State, field: &'static str, tx: &mut Tx) {
    let mut chosen = chosen_fields(&s.features.settings.prefs.str("webhookFields"));
    match chosen.iter().position(|known| *known == field) {
        Some(at) => {
            chosen.remove(at);
        }
        None => chosen.push(field),
    }
    let ordered = chosen_fields(&json!(chosen).to_string());
    change::set(s, "webhookFields", json!(ordered).to_string(), tx);
}

fn save_url(s: &mut State, tx: &mut Tx) {
    let url = drafts::peek(s, URL).text.trim().to_owned();
    change::set(s, URL, url, tx);
}

fn test_payload(format: NotificationWebhookFormat, fields: &str) -> Value {
    let timestamp = chrono::Utc::now().to_rfc3339();
    if format == NotificationWebhookFormat::Discord {
        return json!({
            "content": null,
            "embeds": [{
                "title": "Mirrordweller webhook test",
                "description": "Webhook delivery is configured.",
                "timestamp": &timestamp,
            }]
        });
    }
    let payload = json!({
        "version": 1,
        "event": "test",
        "category": "systemSafety",
        "title": "Mirrordweller webhook test",
        "message": "Webhook delivery is configured.",
        "user": { "id": "", "displayName": "Mirrordweller" },
        "location": "Mirrordweller test world public",
        "locationId": "wrld_00000000-0000-0000-0000-000000000000:12345",
        "worldId": "wrld_00000000-0000-0000-0000-000000000000",
        "worldName": "Mirrordweller test world",
        "timestamp": &timestamp,
        "localTime": webhook_local_time_string(&timestamp),
    });
    filter_generic_webhook_payload(payload, &parse_webhook_fields(fields))
}

fn send_test(s: &mut State, _tx: &mut Tx) {
    let prefs = &s.features.settings.prefs;
    let url = prefs.str(URL).trim().to_owned();
    let format = if prefs.str("webhookFormat") == "discord" {
        NotificationWebhookFormat::Discord
    } else {
        NotificationWebhookFormat::Generic
    };
    let payload = test_payload(format, &prefs.str("webhookFields"));
    s.backend.call(
        "appWebhookSendTest",
        move |host| async move {
            host.send_test_webhook(url, format, payload).await.map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(outcome) => s.ui.toasts.success(i18n::display_with(
                "view.settings.notifications.notifications.webhook.test_sent",
                &[("status", &outcome.status.to_string())],
            )),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn record(k: &Kit, label: &str, record: Option<&WebhookDeliveryRecord>) -> El {
    let said = match record {
        None => words("delivery_never"),
        Some(record) => {
            let status = record
                .status
                .map_or_else(|| words("delivery_no_status"), |status| format!("HTTP {status}"));
            // The other channel has the one event it is named after.
            let event = if record.event.starts_with("auth.") {
                words("delivery_auth")
            } else {
                filters::event_name(&record.event)
            };
            i18n::display_with(
                "view.settings.notifications.notifications.webhook.delivery_record",
                &[
                    ("event", &event),
                    ("status", &status),
                    ("attempts", &record.attempts.to_string()),
                    ("time", &i18n::moment::written(&record.observed_at, i18n::moment::recent)),
                ],
            )
        }
    };
    rows::note(k, &i18n::labelled(label, &said))
}

/// What became of one kind of message, once there was one.
fn channel(k: &Kit, title: &str, snapshot: &WebhookDeliveryChannelSnapshot) -> Option<El> {
    let dropped = snapshot.dropped_count;
    if snapshot.last_success.is_none() && snapshot.last_failure.is_none() && dropped == 0 {
        return None;
    }
    let lines = col()
        .gap(2.0)
        .child(text(title.to_owned()).font(k.ty.small_medium).color(k.c.text_base))
        .child(record(k, &words("delivery_last_success"), snapshot.last_success.as_ref()))
        .child(record(k, &words("delivery_last_failure"), snapshot.last_failure.as_ref()))
        .children((dropped > 0).then(|| {
            let key = "view.settings.notifications.notifications.webhook.delivery_dropped";
            rows::note(k, &i18n::display_with(key, &[("count", &dropped.to_string())]))
        }));
    Some(lines)
}

#[must_use]
pub fn row(s: &State, k: &Kit, entry: &Entry) -> Option<El> {
    let label = i18n::display(entry.label_key);
    let detail = entry.description_key.map(i18n::display);
    let prefs = &s.features.settings.prefs;
    let enabled = prefs.bool("webhookEnabled");
    let posting = enabled || prefs.bool("webhookAuthEventsEnabled");
    let data = &s.features.settings.custom.webhook;
    let control = match entry.id {
        "notifications.webhook.url" => {
            let field = rows::input(k, s, URL, &label, "https://\u{2026}", 280.0, save_url);
            let changed = drafts::peek(s, URL).text.trim() != prefs.str(URL);
            let save = changed.then(|| {
                rows::button(k, "webhook-url-save", &i18n::display("common.actions.save"), save_url)
            });
            rows::controls([Some(field), save].into_iter().flatten())
        }
        "notifications.webhook.filters" => rows::button(
            k,
            "webhook-filters",
            &i18n::display("common.actions.configure"),
            |s, _tx| filters::open(s, Surface::Webhook),
        ),
        "notifications.webhook.send-test" => {
            if posting && !prefs.str(URL).trim().is_empty() {
                rows::button(k, "webhook-test", &label, send_test)
            } else {
                rows::note(k, &i18n::t("ui.settings.webhook_first", "Turn it on and set an address"))
            }
        }
        "notifications.webhook.fields" => {
            return Some(fields(s, k, entry, &label, detail.as_deref(), enabled));
        }
        "notifications.webhook.delivery-status" => {
            let refresh = if data.loading {
                rune_kit::Spinner::new().build(k)
            } else {
                rows::button(k, "webhook-refresh", &i18n::display("common.actions.refresh"), |s, _tx| {
                    load(s);
                })
            };
            let channels: Vec<El> = data
                .delivery
                .iter()
                .flat_map(|delivery| {
                    [
                        channel(k, &words("delivery_activity"), &delivery.notification),
                        channel(k, &words("delivery_auth"), &delivery.auth),
                    ]
                })
                .flatten()
                .collect();
            if channels.is_empty() {
                let nothing = i18n::t("ui.settings.webhook_nothing", "Nothing sent yet");
                return Some(rows::line(k, s, entry.id, &label, Some(&nothing), refresh));
            }
            let head = rows::line(k, s, entry.id, &label, detail.as_deref(), refresh);
            let body = col()
                .w_full()
                .px(if ui::phone() { 8.0 } else { 12.0 })
                .pb(8.0)
                .gap(8.0)
                .children(channels);
            return Some(col().w_full().child(head).child(body));
        }
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

fn fields(s: &State, k: &Kit, entry: &Entry, label: &str, detail: Option<&str>, enabled: bool) -> El {
    let data = &s.features.settings.custom.webhook;
    let open = rows::button(
        k,
        "webhook-fields",
        &i18n::display("common.actions.configure"),
        |s, _tx| {
            let open = &mut s.features.settings.custom.webhook.fields_open;
            *open = !*open;
        },
    );
    let head = rows::line(k, s, entry.id, label, detail, open);
    if !data.fields_open {
        return head;
    }
    let format = s.features.settings.prefs.str("webhookFormat");
    let usable = enabled && format == "generic";
    let chosen = chosen_fields(&s.features.settings.prefs.str("webhookFields"));
    let toggles = if usable {
        rune::row().gap(4.0).flex_wrap().children(FIELDS.iter().map(|(field, key)| {
            let field: &'static str = field;
            ui::chip(k, &format!("field:{field}"), &words(key), chosen.contains(&field), move |s, tx| {
                toggle_field(s, field, tx);
            })
        }))
    } else {
        rows::note(k, &words("fields_disabled_note"))
    };
    let example = |title: String, body: &str| {
        col()
            .gap(2.0)
            .child(text(title).font(k.ty.small_medium).color(k.c.text_base))
            .child(text(body.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap())
    };
    col().w_full().child(head).child(
        col()
            .w_full()
            .px(if ui::phone() { 8.0 } else { 12.0 })
            .pb(8.0)
            .gap(8.0)
            .child(rows::note(k, &words("fields_dialog_note")))
            .child(toggles)
            .child(example(words("generic_example"), GENERIC_EXAMPLE))
            .child(example(words("discord_example"), DISCORD_EXAMPLE)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_chosen_field_means_every_field() {
        assert_eq!(chosen_fields("[]").len(), FIELDS.len());
        assert_eq!(chosen_fields(r#"["title","event","nope"]"#), vec!["event", "title"]);
        assert_eq!(chosen_fields("message, title"), vec!["title", "message"]);
    }
}
