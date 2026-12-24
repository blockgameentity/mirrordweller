//! One open instance: where it is, who is in it, and the way in.

use rune::{El, col, row, text};
use rune_kit::{Badge, ButtonVariant, IconButton, IconButtonVariant, Kit, Menu};

use super::editor::{self, Open};
use super::instances_model::{self, Room};
use super::widgets::{button, note};
use super::{instance_actions, menu, visits};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Friend;
use crate::ui::icons;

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
    let mut list = col().w_full().gap(8.0);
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

fn person(k: &Kit, key: &str, id: String, name: String) -> El {
    let shown = name.clone();
    crate::ui::chip(k, key, &shown, false, move |s, tx| {
        if !id.is_empty() {
            crate::shell::inspect(s, Kind::User, &id, &name, tx);
        }
    })
}

fn people(s: &State, k: &Kit, at: usize, room: &Room) -> Option<El> {
    let here = crate::features::invites::current_location(s) == room.location;
    let friends = friends(s, &room.location);
    let others = others(s, room, here);
    if !here && friends.is_empty() && others.is_empty() {
        return None;
    }
    let mut line = row().w_full().gap(4.0).flex_wrap().items_center();
    if here {
        line = line.child(Badge::new(i18n::display("side_panel.you_are_here")).build(k));
    }
    line = line.children(friends.iter().map(|friend| crate::ui::person_chip(s, k, friend)));
    for (index, (id, name)) in others.into_iter().enumerate() {
        line = line.child(person(k, &format!("room-{at}-person-{index}"), id, name));
    }
    Some(line)
}

fn facts(room: &Room) -> String {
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
        facts.push(i18n::display("dialog.new_instance.queueEnabled") + &format!(" {}", room.queue));
    }
    if room.age_gate {
        facts.push("18+".to_owned());
    }
    if !room.calendar_entry.is_empty() {
        facts.push(i18n::display("component.instance_action_bar.calendar_link.event"));
    }
    facts.join(" · ")
}

fn actions(s: &State, k: &Kit, layer: &mut Vec<El>, at: usize, room: &Room) -> El {
    let id = format!("room-menu-{at}");
    let toggled = id.clone();
    let label = i18n::display("accessibility.more");
    let trigger = IconButton::new(&icons::ELLIPSIS)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .on_press(move |s: &mut State| s.ui.toggle(&toggled))
        .build(k)
        .key(id.clone());
    let mut list = Menu::new(format!("{id}-list"))
        .trigger(trigger)
        .open(s.ui.is_open(&id))
        .on_close(|s: &mut State| s.ui.open = None);
    for (label, act) in instance_actions::entries(s, room) {
        list = list.item(menu::item(&label, act));
    }
    list.build(k, layer)
}

/// `primary` marks the one instance whose Join stands out.
pub fn card(s: &State, k: &Kit, layer: &mut Vec<El>, at: usize, room: &Room, primary: bool) -> El {
    let world = if room.world_name.is_empty() { room.world_id.clone() } else { crate::ui::one_line(&room.world_name) };
    let here = crate::features::invites::current_location(s);
    let location = room.location.clone();
    let variant = if primary { ButtonVariant::Contrast } else { ButtonVariant::Neutral };
    let join = button(k, &format!("join-{at}"), &i18n::display("component.instance_action_bar.join"), variant, move |s, tx| {
        crate::features::invites::launch(s, &location, tx);
    });
    let mut title = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(text(world).font(k.ty.body_medium).color(k.c.text_base).truncate().grow(1.0).w(0.0));
    if let Some(label) = visits::badge(&s.features.groupview.visits, &room.location, &here, chrono::Utc::now()) {
        title = title.child(Badge::new(label).build(k));
    }
    let location = room.location.clone();
    let history = button(
        k,
        &format!("history-{at}"),
        &i18n::t("ui.groupview.history", "History"),
        ButtonVariant::Neutral,
        move |s, _| editor::open(s, Open::Visits { location: location.clone() }),
    );
    let card = col()
        .key(format!("room-{at}"))
        .w_full()
        .padding(10.0)
        .gap(6.0)
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        .child(title);
    let buttons = row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(join)
        .child(history)
        .child(actions(s, k, layer, at, room));
    let mut about = row().w_full().gap(12.0).items_center().flex_wrap().child(note(k, &facts(room)));
    // A group-owned instance names no person.
    if room.owner_id.starts_with("usr_") {
        let id = room.owner_id.clone();
        let name = match s.store.roster.friends.get(&id) {
            _ if !room.owner_name.is_empty() => room.owner_name.clone(),
            Some(friend) => friend.name.clone(),
            None => id.clone(),
        };
        let label = format!("{} {name}", i18n::t("ui.groupview.created_by", "Created by"));
        let target = name.clone();
        let line = note(k, &label)
            .key(format!("owner-{at}"))
            .role("button")
            .label(label.clone())
            .on_press_tx(move |s: &mut State, tx| {
                crate::shell::inspect(s, Kind::User, &id, &target, tx);
            });
        about = about.child(line);
    }
    card.child(about).children(people(s, k, at, room)).child(buttons)
}
