//! The instances tab, fed by the runtime's group instance projection.

use rune::{El, Tx, col, row, spacer};
use rune_kit::{ButtonVariant, Kit};
use serde_json::Value;

use super::instances_model::Room;
use super::model::{list, str_of};
use super::widgets::{button, check, note, problem, scroller};
use super::rooms_view;
use crate::backend::events::Event;
use crate::i18n;
use crate::state::State;

/// Cards drawn before the rest is asked for: a large group has a hundred.
const SHOWN: usize = 20;
const ALL: &str = "rooms-all";

#[derive(Debug, Clone, Default)]
pub struct Instances {
    /// Every group's instances, as last pushed.
    pub rows: Vec<Value>,
    pub error: String,
    pub hide_full: bool,
}

pub fn refresh(s: &mut State, _: &mut Tx) {
    s.backend.call(
        "app__runtime_group_instances_refresh",
        |host| async move {
            host.refresh_runtime_group_instances().await;
            Ok::<(), String>(())
        },
        |_, _, _| {},
    );
}

pub fn on_event(s: &mut State, event: &Event, _: &mut Tx) {
    if event.name != "runtimeGroupInstancesProjection" {
        return;
    }
    apply(s, &event.payload);
}

pub fn apply(s: &mut State, payload: &Value) {
    let (status, user) = (str_of(payload, "status"), str_of(payload, "userId"));
    let me = s.store.me().to_owned();
    let data = &mut s.features.groupview.instances;
    if status == "idle" && user.is_empty() {
        *data = Instances { hide_full: data.hide_full, ..Instances::default() };
        return;
    }
    if user != me {
        return;
    }
    data.error = str_of(payload, "error").to_owned();
    if payload["instances"].is_array() {
        data.rows = list(payload["instances"].clone(), "instances");
        data.rows.iter_mut().for_each(slim);
    }
}

/// What a room shows of its world and its group. The rest of both, descriptions and
/// packages, comes with every instance and is most of its size.
pub fn slim(row: &mut Value) {
    fn keep(row: &mut Value) {
        for part in ["world", "group"] {
            if let Some(whole) = row.get_mut(part).and_then(Value::as_object_mut) {
                whole.retain(|key, _| matches!(key.as_str(), "id" | "groupId" | "name" | "capacity"));
            }
        }
    }
    keep(row);
    if let Some(instance) = row.get_mut("instance") {
        keep(instance);
    }
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, pad: f32) -> El {
    let data = &s.features.groupview.instances;
    let mut rooms = rooms_view::ordered(s);
    let total = rooms.len();
    if data.hide_full {
        rooms.retain(|room| !room.full());
    }
    rooms.sort_by_key(Room::full);
    let mut bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(check(
            k,
            "rooms-hide-full",
            &i18n::display("dialog.world.instances.filter_hide_unavailable"),
            data.hide_full,
            true,
            |s| {
                let data = &mut s.features.groupview.instances;
                data.hide_full = !data.hide_full;
            },
        ))
        .child(spacer());
    if data.hide_full {
        bar = bar.child(note(k, &format!("{}/{total}", rooms.len())));
    }
    bar = bar.child(button(k, "rooms-refresh", &i18n::display("common.actions.refresh"), ButtonVariant::Ghost, refresh));
    let mut body = col().gap(4.0).child(bar);
    if !data.error.is_empty() {
        body = body.child(problem(k, &data.error));
    }
    if total == 0 {
        body = body
            .child(note(k, &i18n::display("dialog.group.overview.no_active_instances")))
            .child(note(k, &i18n::display("dialog.group.overview.no_active_instances_description")));
    }
    let shown = if s.features.groupview.expanded.contains(ALL) { rooms.len() } else { SHOWN };
    for (at, room) in rooms.iter().take(shown).enumerate() {
        body = body.child(rooms_view::card(s, k, layer, at, room, at == 0));
    }
    if rooms.len() > shown {
        let label = rooms_view::show_all(rooms.len());
        body = body.child(crate::ui::text_actions([crate::ui::text_button(k, "rooms-all", &label, |s, _| {
            super::widgets::toggle(s, ALL);
        })]));
    }
    scroller("group-rooms", pad, body)
}
