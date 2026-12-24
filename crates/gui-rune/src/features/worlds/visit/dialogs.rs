//! Naming a room and tying it to a group event.

use rune::{El, TextEdit, col, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Dialog as Modal, Kit, TextInput};
use serde_json::Value;

use super::super::util;
use crate::features::invites::{field, vrchat_json};
use crate::i18n;
use crate::location::parse_location;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

#[derive(Debug, Clone)]
pub(crate) struct Dialog {
    pub location: String,
    pub kind: Kind,
}

#[derive(Debug, Clone)]
pub(crate) enum Kind {
    Rename { name: Box<TextEdit> },
    Calendar { load: Load, events: Vec<Event>, linked: String },
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Event {
    pub id: String,
    pub title: String,
    pub starts: String,
}

/// Events that start within six hours or ended less than six hours ago.
pub(crate) fn nearby(body: &Value, now_ms: i64) -> Vec<Event> {
    const WINDOW: i64 = 6 * 3_600_000;
    let mut events: Vec<(i64, Event)> = body["results"]
        .as_array()
        .or_else(|| body.as_array())
        .into_iter()
        .flatten()
        .filter_map(|event| {
            let start = util::ms(event["startsAt"].as_str()?);
            let end = util::ms(event["endsAt"].as_str()?);
            (start <= now_ms + WINDOW && end >= now_ms - WINDOW).then(|| {
                let event = Event {
                    id: field(event, "id"),
                    title: field(event, "title"),
                    starts: field(event, "startsAt"),
                };
                (start, event)
            })
        })
        .collect();
    events.sort_by_key(|(start, _)| *start);
    events.into_iter().map(|(_, event)| event).collect()
}

pub(crate) fn open(s: &State) -> bool {
    s.features.worlds.room.dialog.is_some()
}

fn close(s: &mut State) {
    s.features.worlds.room.dialog = None;
}

/// The open dialog, if it is still about `location`.
fn current<'a>(s: &'a mut State, location: &str) -> Option<&'a mut Kind> {
    s.features
        .worlds
        .room
        .dialog
        .as_mut()
        .filter(|dialog| dialog.location == location)
        .map(|dialog| &mut dialog.kind)
}

/// Reads the room as VRChat has it now.
fn instance(
    s: &mut State,
    location: &str,
    land: impl FnOnce(&mut State, &str, &Value) + Send + 'static,
) {
    let parsed = parse_location(location);
    let (world, instance) = (parsed.world_id, parsed.instance_id);
    let location = location.to_owned();
    s.backend.call(
        "app__vrchat_instance_get",
        move |host| async move {
            vrchat_json(host.vrchat_remote().instance_get(world, instance).await)
        },
        move |s, result: Result<Value, String>, _| {
            // A room that has ended is not described; nothing to prefill then.
            if let Ok(found) = result {
                land(s, &location, &found);
            }
        },
    );
}

pub(crate) fn rename(s: &mut State, location: &str) {
    s.features.worlds.room.dialog = Some(Dialog {
        location: location.to_owned(),
        kind: Kind::Rename { name: Box::default() },
    });
    instance(s, location, |s, location, found| {
        if let Some(Kind::Rename { name }) = current(s, location) {
            if name.text.is_empty() {
                **name = TextEdit::new(field(found, "displayName"));
            }
        }
    });
}

pub(crate) fn calendar(s: &mut State, location: &str) {
    let Some(group) = parse_location(location).group_id else { return };
    s.features.worlds.room.dialog = Some(Dialog {
        location: location.to_owned(),
        kind: Kind::Calendar { load: Load::Loading, events: Vec::new(), linked: String::new() },
    });
    instance(s, location, |s, location, found| {
        if let Some(Kind::Calendar { linked, .. }) = current(s, location) {
            *linked = field(found, "calendarEntryId");
        }
    });
    let room = location.to_owned();
    s.backend.call(
        "app__vrchat_tools_group_calendar_get",
        move |host| async move { vrchat_json(host.vrchat_remote().group_calendar(group).await) },
        move |s, result: Result<Value, String>, _| {
            let Some(Kind::Calendar { load, events, .. }) = current(s, &room) else { return };
            match result {
                Ok(body) => {
                    *events = nearby(&body, chrono::Utc::now().timestamp_millis());
                    *load = Load::Ready;
                }
                Err(error) => *load = Load::Failed(error),
            }
        },
    );
}

/// Names the room, or clears its name when the field is empty.
fn save_name(s: &mut State) {
    let Some(Dialog { location, kind: Kind::Rename { name } }) = s.features.worlds.room.dialog.take()
    else {
        return;
    };
    let name = name.text.trim().to_owned();
    let sent = (!name.is_empty()).then_some(name);
    s.backend.call(
        "app__vrchat_instance_display_name_set",
        move |host| async move {
            vrchat_json(host.vrchat_remote().instance_display_name(location, sent).await)
        },
        |s, result: Result<Value, String>, _| match result {
            Ok(_) => {
                s.ui.toasts.success(i18n::display("component.instance_action_bar.rename.renamed"));
            }
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("component.instance_action_bar.rename.failed")
            )),
        },
    );
}

fn link(s: &mut State, location: String, event: Option<String>) {
    close(s);
    let done = if event.is_some() {
        "component.instance_action_bar.calendar_link.linked"
    } else {
        "component.instance_action_bar.calendar_link.unlinked"
    };
    s.backend.call(
        "app__vrchat_instance_calendar_link",
        move |host| async move {
            vrchat_json(host.vrchat_remote().instance_calendar_link(location, event).await)
        },
        move |s, result: Result<Value, String>, _| match result {
            Ok(_) => s.ui.toasts.success(i18n::display(done)),
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("component.instance_action_bar.calendar_link.failed")
            )),
        },
    );
}

pub(crate) fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(dialog) = &s.features.worlds.room.dialog else { return };
    let (title, body) = match &dialog.kind {
        Kind::Rename { name } => ("component.instance_action_bar.rename.header", rename_body(k, name)),
        Kind::Calendar { load, events, linked } => (
            "component.instance_action_bar.calendar_link.header",
            event_list(k, &dialog.location, load, events, linked),
        ),
    };
    Modal::new("visit-room", i18n::display(title))
        .open(true)
        .width(440.0)
        .fit()
        .child(col().w_full().gap(12.0).px(16.0).pb(16.0).child(body))
        .on_close(close)
        .build(k, layer);
}

fn rename_body(k: &Kit, name: &TextEdit) -> El {
    let input = TextInput::new(name)
        .label(i18n::display("component.instance_action_bar.rename.header"))
        .on_edit(|s: &mut State| match s.features.worlds.room.dialog.as_mut() {
            Some(Dialog { kind: Kind::Rename { name }, .. }) => name,
            _ => &mut s.side_panel_filter,
        })
        .build(k)
        .key("visit-room-name");
    col()
        .w_full()
        .gap(12.0)
        .child(
            text(i18n::display("component.instance_action_bar.rename.description"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .wrap(),
        )
        .child(input)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(spacer())
                .child(
                    Button::new(i18n::display("common.actions.cancel"))
                        .variant(ButtonVariant::Neutral)
                        .on_press(close)
                        .build(k)
                        .key("visit-room-cancel"),
                )
                .child(
                    Button::new(i18n::display("common.actions.save"))
                        .variant(ButtonVariant::Contrast)
                        .on_press(save_name)
                        .build(k)
                        .key("visit-room-save"),
                ),
        )
}

fn event_list(
    k: &Kit,
    location: &str,
    load: &Load,
    events: &[Event],
    linked: &str,
) -> El {
    if let Some(waiting) = ui::loading(k, load, {
        let location = location.to_owned();
        move |s: &mut State, _tx| calendar(s, &location)
    }) {
        return col().w_full().h(160.0).child(waiting);
    }
    let mut body = col().w_full().gap(6.0);
    if events.is_empty() {
        body = body.child(
            text(i18n::display("component.instance_action_bar.calendar_link.no_events"))
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .wrap(),
        );
    }
    let remove = i18n::display("component.instance_action_bar.calendar_link.remove");
    for event in events {
        let (room, id) = (location.to_owned(), event.id.clone());
        let current = event.id == linked;
        let label = if current {
            remove.clone()
        } else {
            i18n::display("component.instance_action_bar.calendar_link.assign")
        };
        let starts = util::stamp(util::ms(&event.starts), "%Y-%m-%d %H:%M");
        body = body.child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(rune::icon(&icons::CALENDAR, 14.0).color(k.c.icon_faint))
                .child(
                    col()
                        .grow(1.0)
                        .w(0.0)
                        .child(text(event.title.clone()).font(k.ty.ui).color(k.c.text_base).truncate())
                        .child(text(starts).font(k.ty.small).color(k.c.text_muted)),
                )
                .child(
                    Button::new(label)
                        .variant(ButtonVariant::Neutral)
                        .on_press(move |s: &mut State| {
                            link(s, room.clone(), (!current).then(|| id.clone()));
                        })
                        .build(k)
                        .key(format!("visit-event-{}", event.id)),
                ),
        );
    }
    // A link to an event outside the window can still be removed.
    if !linked.is_empty() && events.iter().all(|event| event.id != linked) {
        let room = location.to_owned();
        body = body.child(
            Button::new(remove)
                .variant(ButtonVariant::Neutral)
                .on_press(move |s: &mut State| link(s, room.clone(), None))
                .build(k)
                .key("visit-event-unlink"),
        );
    }
    body
}
