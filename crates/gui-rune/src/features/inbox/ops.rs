//! Marking read, deleting and opening what a notification points at.

use std::sync::Arc;

use rune::Tx;
use serde_json::Value;
use vrcx_0_application::social::{NotificationMarkSeenBatchInput, NotificationMarkSeenBatchItem};

use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

use super::load::{self, now};
use super::model::Note;
use super::store;

const DAY_MS: i64 = 86_400_000;

pub(super) fn find(s: &State, id: &str) -> Option<Value> {
    s.features.inbox.rows.iter().find(|row| Note(row).id() == id).cloned()
}

pub(super) fn type_label(kind: &str) -> String {
    let kind = if kind.is_empty() { "unknown" } else { kind };
    let key = crate::notifications::type_label_key(kind);
    let label = i18n::display(&key);
    if label == key { kind.to_owned() } else { label }
}

pub(super) fn delete(s: &mut State, id: &str) {
    let Some(row) = find(s, id) else { return };
    let label = type_label(&Note(&row).kind());
    let id = id.to_owned();
    let detail = i18n::display_with(
        "view.notifications.modal.delete_the_local_value_log_entry",
        &[("value", &label)],
    );
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("view.notifications.modal.delete_notification_log_entry"),
            detail,
            i18n::display("common.actions.delete"),
            move |s: &mut State, _tx| {
                let (me, id) = (s.features.inbox.user.clone(), id.clone());
                if !s.features.inbox.pending.insert(id.clone()) {
                    return;
                }
                let deleted = id.clone();
                s.backend.blocking(
                    "app__notification_delete",
                    move |host| host.local_data().notification_delete(me, deleted),
                    move |s, result, _tx| {
                        s.features.inbox.pending.remove(&id);
                        match result {
                            Ok(()) => {
                                s.features.inbox.rows.retain(|row| Note(row).id() != id);
                                load::recount(s);
                                s.ui.toasts.success(i18n::display(
                                    "view.notification.success.notification_log_entry_deleted",
                                ));
                            }
                            Err(error) => s.ui.toasts.error(error),
                        }
                    },
                );
            },
        )
        .danger(),
    );
}

fn batch_item(note: Note) -> NotificationMarkSeenBatchItem {
    NotificationMarkSeenBatchItem {
        id: note.id(),
        version: note.version().max(1),
        notification_type: note.kind(),
    }
}

/// Shows the rows as read before VRChat answers.
fn read_locally(s: &mut State, items: &[NotificationMarkSeenBatchItem]) {
    let now = now();
    let (mut seen, mut expired) = (Vec::new(), Vec::new());
    for row in &s.features.inbox.rows {
        let note = Note(row);
        if items.iter().any(|item| item.id == note.id()) {
            if note.pending_invite(now) && note.version() != 2 {
                expired.push(note.id());
            } else {
                seen.push(note.id());
            }
        }
    }
    store::mark_seen(&mut s.features.inbox.rows, &seen);
    store::expire(&mut s.features.inbox.rows, &expired);
    load::recount(s);
}

type Then = Arc<dyn Fn(&mut State) + Send + Sync>;

fn send_read(s: &mut State, items: Vec<NotificationMarkSeenBatchItem>, warn: bool, then: Then) {
    read_locally(s, &items);
    s.backend.call(
        "app__notification_mark_seen_batch",
        move |host| async move {
            let result = host
                .mark_notifications_seen_batch(NotificationMarkSeenBatchInput { items })
                .await
                .map_err(|error| error.to_string())?;
            serde_json::to_value(result).map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            match result {
                Ok(json) => {
                    for item in json["items"].as_array().into_iter().flatten() {
                        if item["state"] != "remoteFailed" {
                            continue;
                        }
                        let id = item["id"].as_str().unwrap_or("").to_owned();
                        s.features.inbox.failed.insert(id);
                        if warn {
                            let detail = item["message"].as_str().unwrap_or("");
                            let title = i18n::display(
                                "view.notifications.toast.marked_read_locally_only",
                            );
                            s.ui.toasts.info(format!("{title} {detail}"));
                        }
                    }
                }
                Err(error) => {
                    s.ui.toasts.error(error);
                    load::load(s);
                }
            }
            then(s);
        },
    );
}

pub(super) fn mark_seen(s: &mut State, id: &str) {
    let Some(row) = find(s, id) else { return };
    let note = Note(&row);
    let now = now();
    if note.unseen(now) || note.pending_invite(now) {
        s.features.inbox.failed.remove(id);
        send_read(s, vec![batch_item(note)], true, Arc::new(|_| {}));
    }
}

fn recent_dismissible(note: Note, now: i64) -> bool {
    !note.unseen(now)
        && !note.expired(now)
        && note.millis() > now - DAY_MS
        && note.dismiss_response().is_some()
}

/// What "mark all as read" would touch.
pub(super) fn markable(s: &State) -> Vec<&Value> {
    let now = now();
    s.features
        .inbox
        .rows
        .iter()
        .filter(|row| {
            let note = Note(row);
            note.unseen(now) || note.pending_invite(now) || recent_dismissible(note, now)
        })
        .collect()
}

pub(super) fn mark_all(s: &mut State) {
    if s.features.inbox.progress.is_some() {
        return;
    }
    s.notified_keys.clear();
    let now = now();
    let (mut read, mut dismiss) = (Vec::new(), Vec::new());
    for row in markable(s) {
        let note = Note(row);
        let dismissable = (note.unseen(now) || recent_dismissible(note, now))
            && note.dismiss_response().is_some();
        if dismissable {
            dismiss.push(note.id());
        } else {
            read.push(batch_item(note));
        }
    }
    let total = read.len() + dismiss.len();
    if total == 0 {
        return;
    }
    s.features.inbox.failed.clear();
    s.features.inbox.progress = Some((0, total));
    dismiss.reverse();
    if read.is_empty() {
        super::ops_answers::dismiss_next(s, dismiss, Vec::new());
        return;
    }
    let count = read.len();
    send_read(
        s,
        read,
        false,
        Arc::new(move |s| {
            step(s, count);
            super::ops_answers::dismiss_next(s, dismiss.clone(), Vec::new());
        }),
    );
}

pub(super) fn step(s: &mut State, count: usize) {
    if let Some((done, _)) = s.features.inbox.progress.as_mut() {
        *done += count;
    }
}

/// Ends "mark all", retrying as plain reads what could not be dismissed.
pub(super) fn finish_mark_all(s: &mut State, fallback: Vec<String>) {
    s.features.inbox.progress = None;
    let items: Vec<_> = fallback
        .iter()
        .filter_map(|id| find(s, id))
        .map(|row| batch_item(Note(&row)))
        .collect();
    if items.is_empty() {
        load::load(s);
    } else {
        send_read(s, items, true, Arc::new(load::load));
    }
}

fn world_target(value: &str) -> String {
    let parsed = crate::location::parse_location(value.trim());
    if parsed.is_real_instance && !parsed.tag.is_empty() {
        parsed.tag
    } else if !parsed.world_id.is_empty() {
        parsed.world_id
    } else {
        value.split(':').next().unwrap_or(value).to_owned()
    }
}

/// Opens a notification's link: an entity in the app, anything else in the browser.
pub(super) fn open_link(s: &mut State, link: &str, tx: &mut Tx) {
    let link = link.trim();
    if link.is_empty() {
        return;
    }
    let (scheme, rest) = link.split_once(':').unwrap_or(("", link));
    match scheme {
        "user" => crate::shell::inspect(s, Kind::User, rest, "", tx),
        "group" => crate::shell::inspect(s, Kind::Group, rest, "", tx),
        "event" => {
            let group = rest.split(',').next().unwrap_or("");
            crate::shell::inspect(s, Kind::Group, group, "", tx);
        }
        "world" => crate::shell::inspect(s, Kind::World, &world_target(rest), "", tx),
        "avatar" => crate::shell::inspect(s, Kind::Avatar, rest, "", tx),
        _ => {
            if let Err(error) = tx.open_url(link) {
                s.ui.toasts.error(error.to_string());
            }
        }
    }
}

/// Opens whoever sent it, or what it links to.
pub(super) fn open_sender(s: &mut State, id: &str, tx: &mut Tx) {
    let Some(row) = find(s, id) else { return };
    let note = Note(&row);
    let (sender, name) = (note.sender_id(), note.sender_name());
    let group = note.group_id();
    if note.is_from_group() && !group.is_empty() {
        crate::shell::inspect(s, Kind::Group, &group, &name, tx);
    } else if !sender.is_empty() {
        crate::shell::inspect(s, Kind::User, &sender, &name, tx);
    } else if !note.str("link").is_empty() {
        open_link(s, &note.str("link"), tx);
    } else {
        s.ui.toasts.info(i18n::display(
            "view.notification.description.this_notification_does_not_expose_a_navigable_sender",
        ));
    }
}
