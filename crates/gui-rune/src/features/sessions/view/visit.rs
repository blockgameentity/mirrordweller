//! One visit's heading: the world, when, how long, who was there.

use rune::{El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

use super::super::model::{self, Who};
use super::super::{actions, control, names, time};
use super::menus::{self, Target};
use super::{count, place};
use crate::location::parse_location;
use crate::state::State;
use crate::{i18n, ui};

const FACES: usize = 5;

/// The length of a visit; the one still going on is measured to now.
fn length(s: &State, at: usize) -> (i64, bool) {
    let Some(session) = s.features.sessions.sessions.get(at) else { return (0, false) };
    let (_, longest) = model::durations(session);
    let recorded = session.duration.unwrap_or(0).max(longest).max(0);
    let started = model::millis(&session.created_at);
    let live = recorded == 0 && at == 0 && s.store.connection.game_running && started > 0;
    if live {
        ((chrono::Utc::now().timestamp_millis() - started).max(0), true)
    } else {
        (recorded, false)
    }
}

fn meta(s: &State, at: usize, length: i64) -> String {
    let Some(session) = s.features.sessions.sessions.get(at) else { return String::new() };
    let summary = model::summary(session);
    let first = if summary.first.is_empty() { &session.created_at } else { &summary.first };
    let mut parts =
        vec![time::range(model::millis(first), model::millis(&summary.last))];
    if length > 0 {
        parts.push(time::duration(length));
    }
    if summary.players > 0 {
        parts.push(count("players_count", summary.players));
    }
    if summary.videos > 0 {
        parts.push(count("videos_count", summary.videos as usize));
    }
    parts.join(" · ")
}

fn badge(k: &Kit, label: String) -> El {
    row()
        .h(18.0)
        .px(6.0)
        .items_center()
        .radius(9.0)
        .border(1.0, k.c.border_muted)
        .child(text(label).font(k.ty.small).color(k.c.text_muted))
}

fn faces(s: &State, k: &Kit, at: usize) -> El {
    let Some(session) = s.features.sessions.sessions.get(at) else { return el() };
    let favorites = &s.store.favorites;
    let friends = model::friends_in_by(
        session,
        |id| favorites.is_friend_favorite(id),
        |id| s.store.roster.friends.contains_key(id),
    );
    if friends.is_empty() {
        return el();
    }
    let key = model::session_key(session);
    let mut line = row().gap(2.0).items_center();
    for who in friends.iter().take(FACES) {
        let Some(friend) = s.store.roster.friends.get(&who.user_id) else { continue };
        let (id, name) = (who.user_id.clone(), friend.name.clone());
        let face = el()
            .role("button")
            .label(friend.name.clone())
            .size(22.0, 22.0)
            .on_press_tx(move |s: &mut State, tx| actions::open_person(s, &id, &name, tx))
            .child(ui::avatar(s, k, friend, 22.0));
        let anchor = format!("sessions-face-{}-{key}", who.user_id);
        line = line.child(crate::shell::person_hover(face, anchor, &who.user_id));
    }
    if friends.len() > FACES {
        let label = count("friends_count", friends.len());
        let extra: Vec<Who> = friends.clone();
        line = line.child(
            Button::new(format!("+{}", friends.len() - FACES))
                .variant(ButtonVariant::Neutral)
                .on_press_tx(move |s: &mut State, tx| {
                    menus::open_here(s, Target::Friends(extra.clone()), tx);
                })
                .build(k)
                .label(label)
                .key(format!("sessions-more-faces-{key}")),
        );
    }
    line
}

pub fn build(s: &State, k: &Kit, at: usize) -> El {
    let slice = &s.features.sessions;
    let Some(session) = slice.sessions.get(at) else { return el() };
    let key = model::session_key(session);
    let location = session.location.clone();
    let parsed = parse_location(&location);
    let world_id =
        if session.world_id.is_empty() { parsed.world_id } else { session.world_id.clone() };
    let world = names::world(s, &session.world_name, &world_id);
    let open = control::is_open(s, &key);
    let (length, live) = length(s, at);
    let meta = meta(s, at, length);

    let (target, title) = (location.clone(), world.clone());
    let mut access = None;
    let mut first = row().w_full().min_w(0.0).gap(8.0).items_center();
    if place::restricted(s, &location) {
        first = first.child(place::hidden(k, &key));
    } else {
        let mut name = text(world.clone())
            .key(format!("sessions-world-{key}"))
            .role("button")
            .label(world.clone())
            .font(k.ty.body_medium)
            .color(k.c.text_base)
            .hover_fill(k.c.hover)
            .radius(4.0)
            .truncate()
            .shrink()
            .min_w(0.0)
            .on_press_tx(move |s: &mut State, tx| actions::open_world(s, &target, &title, tx));
        if let Some(number) = place::number_help(s, &location) {
            name = name.help(number);
        }
        let group = names::group(s, &session.group_name, &location);
        first = first.child(name);
        // On a phone the name of a group does not fit beside the world's.
        first = if ui::phone() && !group.is_empty() {
            let words = place::words(s, k, &location, &group, &key);
            if !words.is_empty() {
                access = Some(row().w_full().min_w(0.0).gap(6.0).items_center().children(words));
            }
            first.children(place::flag(k, &location, &key)).children(place::marks(s, k, &location, &key))
        } else {
            first.children(place::details(s, k, &location, &group, &key))
        };
    }
    let second = text(meta.clone()).font(k.ty.small).color(k.c.text_muted).truncate().w_full();

    let place = Target::Place {
        location: location.clone(),
        world_id,
        world_name: world.clone(),
        group_name: session.group_name.clone(),
    };
    let mut line = row()
        .key(format!("sessions-visit-{key}"))
        .label(format!("{world}, {meta}"))
        .w_full()
        .h(if access.is_some() { 66.0 } else { 50.0 })
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .fill(k.c.surface_raised)
        .on_secondary_press(move |s: &mut State, point, _| {
            menus::open_at(s, place.clone(), point);
        });
    if session.remote {
        line = line.child(el().w(14.0));
    } else {
        let toggled = key.clone();
        line = line
            .role("button")
            .hover_fill(k.c.hover)
            .on_press(move |s: &mut State| control::toggle_session(s, &toggled))
            .child(crate::ui::motion::chevron(open, 14.0, k.c.icon_faint));
    }
    line = line.child(col().grow(1.0).w(0.0).min_w(0.0).gap(2.0).child(first).children(access).child(second));
    if session.remote {
        line = line.child(
            badge(k, i18n::display("view.game_log.sessions.other_device"))
                .key(format!("sessions-remote-{key}"))
                .help(i18n::display("view.game_log.sessions.other_device_description")),
        );
    }
    line = line.child(faces(s, k, at));
    if live {
        line = line.child(badge(k, i18n::display("common.current_session")));
    }
    line
}
