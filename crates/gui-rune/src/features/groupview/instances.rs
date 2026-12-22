//! The instances tab, fed by the runtime's group instance projection.

use rune::{El, Tx, col, row, spacer, text};
use rune_kit::{ButtonVariant, Kit, Menu};
use serde_json::Value;

use super::instances_model::{self, Room};
use super::model::{list, str_of};
use super::widgets::{button, check, note, problem, scroller};
use super::{instance_actions, menu};
use crate::backend::events::Event;
use crate::i18n;
use crate::state::State;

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
    }
}

fn card(s: &State, k: &Kit, layer: &mut Vec<El>, at: usize, room: &Room) -> El {
    let world = if room.world_name.is_empty() { room.world_id.clone() } else { room.world_name.clone() };
    let mut facts = Vec::new();
    if !room.name.is_empty() {
        facts.push(format!("#{}", room.name));
    }
    facts.push(if room.capacity > 0 {
        format!("{}/{}", room.users, room.capacity)
    } else {
        room.users.to_string()
    });
    if room.queue > 0 {
        facts.push(i18n::t("ui.groupview.queue", "Queue") + &format!(" {}", room.queue));
    }
    if room.age_gate {
        facts.push("18+".to_owned());
    }
    if !room.calendar_entry.is_empty() {
        facts.push(i18n::t("ui.groupview.has_event", "Event"));
    }
    let location = room.location.clone();
    let join = button(k, &format!("join-{at}"), &i18n::t("ui.groupview.join_instance", "Join"), ButtonVariant::Neutral, move |s, tx| {
        crate::features::invites::launch(s, &location, tx);
    });
    let id = format!("room-menu-{at}");
    let toggled = id.clone();
    let trigger = button(k, &id, &i18n::t("ui.groupview.more", "More"), ButtonVariant::Ghost, move |s, _| {
        s.ui.toggle(&toggled);
    });
    let mut actions = Menu::new(format!("{id}-list"))
        .trigger(trigger)
        .open(s.ui.is_open(&id))
        .on_close(|s: &mut State| s.ui.open = None);
    for (label, act) in instance_actions::entries(s, room) {
        actions = actions.item(menu::item(&label, act));
    }
    let friends: Vec<El> = s
        .store
        .roster
        .friends
        .values()
        .filter(|friend| friend.instance() == Some(room.location.as_str()))
        .map(|friend| crate::ui::person_chip(s, k, friend))
        .collect();
    let mut card = col()
        .key(format!("room-{at}"))
        .w_full()
        .py(8.0)
        .gap(4.0)
        .child(text(world).font(k.ty.ui_medium).color(k.c.text_base).truncate().w_full())
        .child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(note(k, &facts.join(" · ")))
                .child(spacer())
                .child(join)
                .child(actions.build(k, layer)),
        );
    if !friends.is_empty() {
        card = card.child(row().w_full().gap(4.0).flex_wrap().children(friends));
    }
    card
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, pad: f32) -> El {
    let data = &s.features.groupview.instances;
    let mut rooms = instances_model::of_group(s);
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
    for (at, room) in rooms.iter().enumerate() {
        body = body.child(card(s, k, layer, at, room));
    }
    scroller("group-rooms", pad, body)
}
