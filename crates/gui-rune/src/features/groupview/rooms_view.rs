//! One open instance: where it is, who is in it, and the way in.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Menu};

use super::instances_model::{self, Room};
use super::widgets::note;
use super::{instance_actions, visits};
use crate::i18n;
use crate::state::State;
use crate::store::Friend;
use crate::ui::detail::{Guest, guest, guests};
use crate::ui::{location_flag, more_button};

/// Rooms drawn at a time.
const STEP: usize = 20;

pub fn friends<'a>(s: &'a State, location: &str) -> Vec<&'a Friend> {
    let mut friends: Vec<&Friend> = s
        .store
        .roster
        .friends
        .values()
        .filter(|friend| friend.instance() == Some(location))
        .collect();
    friends.sort_by(|a, b| a.name.cmp(&b.name));
    friends
}

/// The open instances, the ones with friends first.
pub fn ordered(s: &State) -> Vec<Room> {
    let mut rooms = instances_model::of_group(s);
    let here = crate::features::invites::current_location(s);
    rooms.sort_by_key(|room| {
        (room.location != here, std::cmp::Reverse(friends(s, &room.location).len()), room.full())
    });
    rooms
}

/// The rooms, more of them as the end comes into view: a large group has a hundred.
pub fn list(s: &State, k: &Kit, layer: &mut Vec<El>, rooms: &[Room], join_first: bool) -> El {
    let shown = STEP * (s.features.groupview.instances.more + 1);
    let mut list = col().w_full();
    for (at, room) in rooms.iter().take(shown).enumerate() {
        list = list.child(card(s, k, layer, at, room, at == 0 && join_first));
    }
    list.children((rooms.len() > shown).then(|| {
        crate::ui::more(k, "rooms-more", shown, None, |s, _| s.features.groupview.instances.more += 1)
    }))
}

/// Named people who are not friends: from the instance's own answer, and from
/// the game log when the user is in it.
fn others(s: &State, room: &Room, here: bool) -> Vec<(String, String)> {
    let mut people = room.people.clone();
    if here {
        let logged = s.features.now.players.players.iter();
        people.extend(logged.map(|it| (it.user_id.clone(), it.name.clone())));
    }
    let me = s.store.me();
    let mut seen = std::collections::BTreeSet::new();
    people.retain(|(id, name)| {
        !name.is_empty()
            && id != me
            && !s.store.roster.friends.contains_key(id)
            && seen.insert(if id.is_empty() { name.clone() } else { id.clone() })
    });
    people
}

/// Who is in it, whoever made it among them.
fn people(s: &State, k: &Kit, at: usize, room: &Room, here: bool) -> Option<El> {
    let friends = friends(s, &room.location);
    let mut known: Vec<(String, String)> =
        friends.iter().map(|friend| (friend.id.clone(), friend.name.clone())).collect();
    known.extend(others(s, room, here));
    // A group-owned instance names no person.
    let owned = room.owner_id.starts_with("usr_") && !room.owner_name.is_empty();
    if owned && known.iter().all(|(id, _)| *id != room.owner_id) {
        known.push((room.owner_id.clone(), room.owner_name.clone()));
    }
    let chips = known.into_iter().enumerate().map(|(index, (id, name))| {
        let note = crate::shell::dwell_since(s, &id, &room.location)
            .map(|since| i18n::duration::text(chrono::Utc::now().timestamp_millis() - since));
        let creator = id == room.owner_id && !id.is_empty();
        let someone = Guest { creator, id, name, note: note.unwrap_or_default() };
        guest(s, k, format!("room-{at}-person-{index}"), &someone)
    });
    guests(chips.collect())
}

/// `#12345`, or the name its opener gave the room.
fn tag(name: &str) -> String {
    if name.bytes().all(|byte| byte.is_ascii_digit()) { format!("#{name}") } else { name.to_owned() }
}

fn facts(room: &Room) -> String {
    let mut facts = Vec::new();
    if !room.name.is_empty() {
        facts.push(tag(&room.name));
    }
    facts.push(if room.capacity > 0 {
        format!("{}/{}", room.users, room.capacity)
    } else {
        room.users.to_string()
    });
    if room.queue > 0 {
        facts.push(i18n::display("dialog.new_instance.queueEnabled") + &format!(" {}", room.queue));
    }
    if !room.calendar_entry.is_empty() {
        facts.push(i18n::display("component.instance_action_bar.calendar_link.event"));
    }
    facts.join(" · ")
}

fn menu_key(at: usize) -> String {
    format!("room-menu-{at}")
}

fn actions(s: &State, k: &Kit, layer: &mut Vec<El>, at: usize, room: &Room) -> El {
    let id = menu_key(at);
    let trigger = more_button(k, id.clone(), &id);
    let mut list = Menu::new(format!("{id}-list"))
        .trigger(trigger)
        .open(s.ui.is_open(&id))
        .on_close(|s: &mut State| s.ui.open = None);
    for entry in instance_actions::entries(s, room) {
        list = match entry {
            Some(item) => list.item(item),
            None => list.separator(),
        };
    }
    list.build(k, layer)
}

/// `primary` marks the one instance whose Join stands out.
pub fn card(s: &State, k: &Kit, layer: &mut Vec<El>, at: usize, room: &Room, primary: bool) -> El {
    let world = if room.world_name.is_empty() { room.world_id.clone() } else { crate::ui::one_line(&room.world_name) };
    let here = crate::features::invites::current_location(s);
    let location = room.location.clone();
    let variant = if primary { ButtonVariant::Contrast } else { ButtonVariant::Neutral };
    let join = Button::new(i18n::display("component.instance_action_bar.join"))
        .variant(variant)
        .control_size(ControlSize::Small)
        .on_press_tx(move |s: &mut State, tx| crate::features::invites::launch(s, &location, tx))
        .build(k)
        .key(format!("join-{at}"));
    let title = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .children(location_flag(k, &room.location))
        .child(text(world).font(k.ty.ui_medium).color(k.c.text_base).truncate().grow(1.0).w(0.0));
    let age = room.age_gate.then(|| crate::ui::age_mark(k, format!("room-{at}-age")));
    let about = col().grow(1.0).w(0.0).gap(2.0).child(title).child(
        row().w_full().gap(6.0).items_center().children(age).child(note(k, &facts(room)).shrink()),
    );
    let head = row().w_full().gap(4.0).items_center().child(about).child(join).child(actions(s, k, layer, at, room));
    let mut labels = Vec::new();
    if here == room.location {
        labels.push(i18n::display("side_panel.you_are_here"));
    }
    labels.extend(visits::badge(&s.features.groupview.visits, &room.location, &here, chrono::Utc::now()));
    let line = col().key(format!("room-{at}")).w_full().py(10.0).gap(6.0);
    // A line parts a room from the one above it.
    let line = if at == 0 { line } else { line.border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_muted) };
    let line = crate::ui::right_click(line, menu_key(at));
    line.child(head).children(crate::ui::tags(k, &labels)).children(people(s, k, at, room, here == room.location))
}
