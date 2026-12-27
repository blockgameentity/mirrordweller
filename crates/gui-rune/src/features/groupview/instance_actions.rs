//! What can be done with one of the group's instances.

use rune::{El, col};
use rune_kit::{ButtonVariant, Kit, MenuItem, Spinner};
use serde_json::Value;

use super::api::unwrap;
use super::editor::{self, Open, shell};
use super::instances_model::Room;
use super::menu::item;
use super::model::{can, str_of};
use super::widgets::{button, footer, form, input, note};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{Confirm, icons};

fn vrc_plus(s: &State) -> bool {
    let Some(session) = &s.store.session else { return false };
    let user = &session.user;
    let get = |key: &str| user.get(key);
    get("$isVRCPlus").and_then(Value::as_bool) == Some(true)
        || get("tags")
            .and_then(Value::as_array)
            .is_some_and(|tags| tags.iter().any(|tag| tag.as_str() == Some("system_supporter")))
}

pub fn can_close(group: &Value, room: &Room, me: &str) -> bool {
    (!me.is_empty() && room.owner_id == me) || can(group, "group-instance-moderate")
}

fn can_rename(s: &State, room: &Room) -> bool {
    let group = &s.features.groupview.profile;
    let me = s.store.me();
    (!me.is_empty() && room.owner_id == me && vrc_plus(s))
        || (room.owner_id == s.features.groupview.id && can(group, "group-instance-manage"))
}

fn can_link(group: &Value) -> bool {
    can(group, "group-instance-manage") && can(group, "group-instance-calendar-link")
}

/// The room's menu; `None` is a line between two groups.
pub fn entries(s: &State, room: &Room) -> Vec<Option<MenuItem>> {
    let group = &s.features.groupview.profile;
    let (it, location) = (room.clone(), room.location.clone());
    let mut out = vec![
        Some(
            item(&i18n::display("dialog.launch.self_invite"), move |s, _| self_invite(s, &it))
                .icon(&icons::LOG_IN),
        ),
        Some(
            item(&i18n::t("ui.groupview.invite_others", "Invite others"), move |s, tx| {
                crate::features::invites::invite_to_instance(s, &location, Vec::new(), tx);
            })
            .icon(&icons::USER_PLUS),
        ),
        None,
    ];
    let (world, name) = (room.world_id.clone(), room.world_name.clone());
    out.push(Some(
        item(&i18n::t("ui.dock.view_world", "View world"), move |s, tx| {
            crate::shell::inspect(s, crate::entitydialog::Kind::World, &world, &name, tx);
        })
        .icon(&icons::GLOBE),
    ));
    let (it, location) = (room.clone(), room.location.clone());
    out.push(Some(
        item(&i18n::t("ui.groupview.refresh_info", "Refresh instance info"), move |s, _| refresh_info(s, &it))
            .icon(&icons::REFRESH_CW),
    ));
    out.push(Some(
        item(&i18n::t("ui.groupview.history", "History"), move |s, _| {
            editor::open(s, Open::Visits { location: location.clone() });
        })
        .icon(&icons::HISTORY),
    ));
    if can_rename(s, room) {
        let location = room.location.clone();
        out.push(Some(
            item(&i18n::t("ui.groupview.rename_instance", "Rename instance"), move |s, _| {
                editor::open(s, Open::Rename { location: location.clone() });
            })
            .icon(&icons::PENCIL),
        ));
    }
    if can_link(group) {
        let location = room.location.clone();
        out.push(Some(
            item(&i18n::t("ui.groupview.link_event", "Link calendar event"), move |s, _| open_link(s, &location))
                .icon(&icons::CALENDAR),
        ));
    }
    if can_close(group, room, s.store.me()) {
        let location = room.location.clone();
        let label = i18n::display("dialog.instance.action.close_instance");
        let close_room = item(&label, move |s, _| {
            let location = location.clone();
            s.ui.confirm = Some(
                Confirm::new(
                    i18n::display("confirm.title"),
                    i18n::display("confirm.close_instance"),
                    i18n::display("dialog.instance.action.close_instance"),
                    move |s, _| close(s, location.clone()),
                )
                .danger(),
            );
        });
        out.push(None);
        out.push(Some(close_room.icon(&icons::X).danger(true)));
    }
    out
}

fn self_invite(s: &mut State, room: &Room) {
    let (world, instance, short) = (room.world_id.clone(), room.instance_id.clone(), room.short_name.clone());
    s.backend.call(
        "app__vrchat_instance_self_invite",
        move |host| async move { unwrap(host.vrchat_remote().instance_self_invite(world, instance, short).await) },
        |s, result: Result<Value, String>, _| match result {
            Ok(_) => s.ui.toasts.success(i18n::display("message.invite.self_sent")),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Reads one instance again and takes its counts over the pushed ones.
fn refresh_info(s: &mut State, room: &Room) {
    let (world, instance) = (room.world_id.clone(), room.instance_id.clone());
    let location = room.location.clone();
    s.backend.call(
        "app__vrchat_instance_get",
        move |host| async move { unwrap(host.vrchat_remote().instance_get(world, instance).await) },
        move |s, result: Result<Value, String>, _| match result {
            Ok(body) => {
                s.store.closed.learn(&body);
                for row in &mut s.features.groupview.instances.rows {
                    let same = str_of(row, "location") == location || str_of(row, "tag") == location;
                    if let (true, Some(row), Some(new)) = (same, row.as_object_mut(), body.as_object()) {
                        row.extend(new.clone());
                    }
                    if same {
                        super::instances::slim(row);
                    }
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn close(s: &mut State, location: String) {
    let closed = location.clone();
    s.backend.call(
        "app__vrchat_instance_close",
        move |host| async move { unwrap(host.vrchat_remote().instance_close(location, false).await) },
        move |s, result: Result<Value, String>, tx| match result {
            Ok(_) => {
                s.ui.toasts.success(i18n::display("dialog.instance.label.instance_closed"));
                s.features
                    .groupview
                    .instances
                    .rows
                    .retain(|row| str_of(row, "location") != closed && str_of(row, "tag") != closed);
                super::instances::refresh(s, tx);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn rename(s: &mut State, location: String) {
    let name = s.features.groupview.forms.name.text.trim().to_owned();
    s.features.groupview.forms.saving = true;
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let name = (!name.is_empty()).then_some(name);
    s.backend.call(
        "app__vrchat_instance_display_name_set",
        move |host| async move { unwrap(host.vrchat_remote().instance_display_name(location, name).await) },
        move |s, result: Result<Value, String>, tx| {
            let done = i18n::display("component.instance_action_bar.rename.renamed");
            let failed = i18n::t("ui.groupview.rename_failed", "Could not rename the instance");
            if editor::done(s, &id, generation, result.map(|_| ()), &done, &failed) {
                super::instances::refresh(s, tx);
            }
        },
    );
}

pub fn rename_dialog(s: &State, k: &Kit, layer: &mut Vec<El>, location: &str) {
    let forms = &s.features.groupview.forms;
    let title = i18n::t("ui.groupview.rename_instance", "Rename instance");
    let location = location.to_owned();
    let body = form("instance-rename")
        .child(input(k, "instance-name", &title, &forms.name, |s| &mut s.features.groupview.forms.name))
        .child(footer(k, &title, !forms.saving, None, move |s, _| rename(s, location.clone())));
    shell(k, layer, "group-instance-rename", &title, "", 420.0, body);
}

fn open_link(s: &mut State, location: &str) {
    editor::open(s, Open::CalendarLink { location: location.to_owned() });
    super::events::ensure(s);
}

/// Events running now or starting within six hours.
pub fn linkable(rows: &[Value], now: chrono::DateTime<chrono::Utc>) -> Vec<&Value> {
    let time = |row: &Value, key: &str| chrono::DateTime::parse_from_rfc3339(str_of(row, key)).ok();
    let six = chrono::Duration::hours(6);
    let mut rows: Vec<&Value> = rows
        .iter()
        .filter(|row| {
            time(row, "startsAt").is_some_and(|at| at <= now + six)
                && time(row, "endsAt").is_some_and(|at| at >= now - six)
        })
        .collect();
    rows.sort_by_key(|row| time(row, "startsAt"));
    rows
}

fn link(s: &mut State, location: String, event: Option<String>) {
    s.features.groupview.forms.saving = true;
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    s.backend.call(
        "app__vrchat_instance_calendar_link_set",
        move |host| async move { unwrap(host.vrchat_remote().instance_calendar_link(location, event).await) },
        move |s, result: Result<Value, String>, tx| {
            let done = i18n::t("ui.groupview.event_linked", "Instance updated");
            let failed = i18n::t("ui.groupview.link_failed", "Could not link the event");
            if editor::done(s, &id, generation, result.map(|_| ()), &done, &failed) {
                super::instances::refresh(s, tx);
            }
        },
    );
}

pub fn link_dialog(s: &State, k: &Kit, layer: &mut Vec<El>, location: &str) {
    let data = &s.features.groupview.events;
    let title = i18n::t("ui.groupview.link_event", "Link calendar event");
    let mut body = col().key("instance-link").w_full().gap(4.0);
    let rows = linkable(&data.rows, chrono::Utc::now());
    match &data.load {
        Load::Loading => body = body.child(Spinner::new().build(k)),
        _ if rows.is_empty() => body = body.child(note(k, &i18n::t("ui.groupview.no_linkable_events", "No events are running or about to start"))),
        _ => {}
    }
    for (at, row) in rows.iter().enumerate() {
        let (location, event) = (location.to_owned(), super::events_model::id(row).to_owned());
        let label = format!("{} · {}", str_of(row, "title"), super::model::date(str_of(row, "startsAt")));
        body = body.child(button(k, &format!("link-{at}"), &label, ButtonVariant::Neutral, move |s, _| {
            link(s, location.clone(), Some(event.clone()));
        }));
    }
    let location = location.to_owned();
    let unlink = i18n::t("ui.groupview.unlink_event", "Remove the linked event");
    body = body.child(button(k, "link-none", &unlink, ButtonVariant::Neutral, move |s, _| {
        link(s, location.clone(), None);
    }));
    shell(k, layer, "group-instance-link", &title, "", 460.0, body);
}
