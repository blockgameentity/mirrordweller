//! The group events a room can be tied to.

use rune::{El, col, row};
use rune_kit::{Kit, Spinner};
use serde_json::Value;

use super::edit::{Open, close};
use super::instance_actions;
use super::model::answer;
use super::widgets::{caption, date_time, note, small};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct Event {
    pub id: String,
    pub title: String,
    pub starts: String,
}

/// Events that start within six hours or ended less than six hours ago.
fn nearby(body: &Value, now_ms: i64) -> Vec<Event> {
    const WINDOW: i64 = 6 * 3_600_000;
    let at = |event: &Value, key: &str| {
        event[key]
            .as_str()
            .and_then(|iso| chrono::DateTime::parse_from_rfc3339(iso).ok())
            .map(|time| time.timestamp_millis())
    };
    body["results"]
        .as_array()
        .or_else(|| body.as_array())
        .into_iter()
        .flatten()
        .filter(|event| {
            at(event, "startsAt").is_some_and(|start| start <= now_ms + WINDOW)
                && at(event, "endsAt").is_some_and(|end| end >= now_ms - WINDOW)
        })
        .map(|event| Event {
            id: event["id"].as_str().unwrap_or_default().to_owned(),
            title: event["title"].as_str().unwrap_or_default().to_owned(),
            starts: event["startsAt"].as_str().unwrap_or_default().to_owned(),
        })
        .collect()
}

pub fn calendar(s: &mut State, location: String) {
    let wv = &s.features.worldview;
    let Some(group) = crate::location::parse_location(&location).group_id else {
        return;
    };
    let linked =
        wv.rooms.details.get(&location).map(|d| d.text("calendarEntryId").to_owned()).unwrap_or_default();
    let generation = wv.generation;
    let room = location.clone();
    s.features.worldview.forms.open =
        Some(Open::Calendar { location, linked, load: Load::Loading, events: Vec::new() });
    s.backend.call(
        "app__vrchat_tools_group_calendar_get",
        move |host| async move { host.vrchat_remote().group_calendar(group).await },
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let Some(Open::Calendar { location, load, events, .. }) = s.features.worldview.forms.open.as_mut()
            else {
                return;
            };
            if *location != room {
                return;
            }
            match result.and_then(|r| answer(r.status, &r.data)) {
                Ok(body) => {
                    *events = nearby(&body, chrono::Utc::now().timestamp_millis());
                    *load = Load::Ready;
                }
                Err(error) => *load = Load::Failed(error),
            }
        },
    );
}

pub fn event_list(k: &Kit, location: &str, linked: &str, load: &Load, events: &[Event]) -> El {
    let mut body = col().key("world-events").w_full().gap(6.0);
    match load {
        Load::Idle | Load::Loading => return body.child(Spinner::new().build(k)),
        Load::Failed(error) => return body.child(note(k, error)),
        Load::Ready => {}
    }
    if events.is_empty() {
        body = body.child(note(k, &i18n::display("component.instance_action_bar.calendar_link.no_events")));
    }
    for event in events {
        let (room, id) = (location.to_owned(), event.id.clone());
        let current = event.id == linked;
        let assign = i18n::display(if current {
            "component.instance_action_bar.calendar_link.remove"
        } else {
            "component.instance_action_bar.calendar_link.assign"
        });
        body = body.child(
            row()
                .key(format!("event-{}", event.id))
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(note(k, &event.title))
                        .child(caption(k, &date_time(&event.starts))),
                )
                .child(small(k, format!("assign-{}", event.id), assign, move |s, _| {
                    close(s);
                    instance_actions::link_event(s, room.clone(), (!current).then(|| id.clone()));
                })),
        );
    }
    // A link to an event outside the window can still be removed.
    if !linked.is_empty() && events.iter().all(|event| event.id != linked) {
        let room = location.to_owned();
        let label = i18n::display("component.instance_action_bar.calendar_link.remove");
        body = body.child(small(k, "event-unlink", label, move |s, _| {
            close(s);
            instance_actions::link_event(s, room.clone(), None);
        }));
    }
    body
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_events_near_now_can_be_linked() {
        let body = json!({"results": [
            {"id": "a", "startsAt": "2026-01-01T12:00:00Z", "endsAt": "2026-01-01T13:00:00Z"},
            {"id": "b", "startsAt": "2026-01-03T12:00:00Z", "endsAt": "2026-01-03T13:00:00Z"},
        ]});
        let now = chrono::DateTime::parse_from_rfc3339("2026-01-01T14:00:00Z").expect("time").timestamp_millis();
        let found: Vec<String> = nearby(&body, now).into_iter().map(|event| event.id).collect();
        assert_eq!(found, ["a"]);
    }
}
