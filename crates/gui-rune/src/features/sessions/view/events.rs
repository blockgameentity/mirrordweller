//! What happened inside a visit: arrivals, departures and videos.

use rune::{El, col, el, row, spacer, text};
use rune_kit::Kit;

use super::super::model::{self, Who};
use super::super::{actions, control, time};
use super::menus::{self, Target};
use super::count;
use crate::state::State;
use crate::ui::icons;
use crate::i18n;

fn line(k: &Kit, key: String) -> El {
    row()
        .key(key)
        .w_full()
        .max_w(640.0)
        .h(30.0)
        .pl(20.0)
        .pr(8.0)
        .gap(8.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
}

fn clock(s: &State, k: &Kit, at: &str, key: &str) -> El {
    let hour12 = s.features.sessions.prefs.hour12;
    let at = model::millis(at);
    text(time::clock(at, hour12))
        .key(format!("sessions-time-{key}"))
        .font(k.ty.small)
        .color(k.c.text_faint)
        .help(time::full(at, hour12))
        .w(if hour12 { 62.0 } else { 40.0 })
}

/// A star for a favourite, a heart for a friend.
pub fn affinity(s: &State, k: &Kit, user_id: &str, key: String) -> El {
    let slot = col().key(key).size(14.0, 14.0).center();
    let mark = |slot: El, icon: &'static rune::Icon, name: &str, color| {
        let name = i18n::display(name);
        slot.help(name.clone()).label(name).child(rune::icon(icon, 12.0).color(color))
    };
    if user_id.is_empty() {
        slot
    } else if s.store.favorites.is_friend_favorite(user_id) {
        mark(slot, &icons::STAR, "common.affinity.favorite", k.c.icon_accent)
    } else if s.store.roster.friends.contains_key(user_id) {
        mark(slot, &icons::HEART, "common.affinity.friend", k.c.icon_base)
    } else {
        slot
    }
}

fn label(kind: &str) -> String {
    i18n::display(&format!("view.game_log.filters.{}", model::filter_kind(kind)))
}

fn icon(k: &Kit, kind: &str) -> El {
    let glyph = if model::is_join(kind) { &icons::LOG_IN } else { &icons::LOG_OUT };
    rune::icon(glyph, 13.0).color(k.c.icon_faint)
}

/// A person's name, opening their profile.
fn name(k: &Kit, who: &Who, key: String) -> El {
    let shown = if who.name.is_empty() {
        i18n::display("view.game_log.sessions.unknown_user")
    } else {
        who.name.clone()
    };
    let cell = text(shown.clone()).key(key).font(k.ty.ui_medium).truncate().shrink().min_w(0.0);
    if who.name.is_empty() && who.user_id.is_empty() {
        return cell.color(k.c.text_muted);
    }
    let (id, title) = (who.user_id.clone(), who.name.clone());
    cell.color(k.c.text_base)
        .role("button")
        .label(shown)
        .radius(4.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| actions::open_person(s, &id, &title, tx))
}

fn duration(k: &Kit, ms: i64) -> El {
    let shown = if ms > 0 { time::duration(ms) } else { String::new() };
    row().w(56.0).child(spacer()).child(text(shown).font(k.ty.small).color(k.c.text_muted))
}

fn person_menu(line: El, who: &Who, kind: &str) -> El {
    let target = Target::Person {
        user_id: who.user_id.clone(),
        name: who.name.clone(),
        kind: kind.to_owned(),
    };
    line.on_secondary_press(move |s: &mut State, at, _| menus::open_at(s, target.clone(), at))
}

/// One arrival or departure, or a group of them.
pub fn event(s: &State, k: &Kit, at: usize, index: usize) -> El {
    let Some(session) = s.features.sessions.sessions.get(at) else { return el() };
    let Some(event) = session.events.get(index) else { return el() };
    let kind = event.type_.clone();
    let key = format!("{}|{index}", model::session_key(session));
    if matches!(kind.as_str(), "JoinGroup" | "LeftGroup") {
        return group(s, k, at, index, &key);
    }
    let Some(who) = model::members(event).into_iter().next() else { return el() };
    let spent = if model::is_join(&kind) {
        0
    } else {
        model::duration_of(&model::durations(session).0, &who.user_id, &who.name)
    };
    let row = line(k, format!("sessions-event-{key}"))
        .label(format!("{} {}", who.name, label(&kind)))
        .child(clock(s, k, &who.at, &key))
        .child(icon(k, &kind))
        .child(affinity(s, k, &who.user_id, format!("sessions-affinity-{key}")))
        .child(
            row_of(name(k, &who, format!("sessions-name-{key}"))),
        )
        .child(text(label(&kind)).font(k.ty.small).color(k.c.text_faint).truncate())
        .child(duration(k, spent));
    person_menu(row, &who, &kind)
}

/// Gives a name the room left over without stretching its hover.
fn row_of(child: El) -> El {
    row().grow(1.0).w(0.0).min_w(0.0).child(child)
}

fn group(s: &State, k: &Kit, at: usize, index: usize, key: &str) -> El {
    let Some(session) = s.features.sessions.sessions.get(at) else { return el() };
    let Some(event) = session.events.get(index) else { return el() };
    let kind = event.type_.clone();
    let total = model::group_count(event);
    let friends = model::members(event)
        .iter()
        .filter(|who| s.store.roster.friends.contains_key(&who.user_id))
        .count();
    let open = s.features.sessions.open_groups.contains(key);
    let players = count("players_count", total);
    let mut who = players.clone();
    if friends > 0 {
        who = format!("{who} · {}", count("friends_count", friends));
    }
    let chevron = if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
    let toggled = key.to_owned();
    let target = Target::Person { user_id: String::new(), name: String::new(), kind: kind.clone() };
    line(k, format!("sessions-group-{key}"))
        .role("button")
        .label(format!("{} {players}", label(&kind)))
        .on_press(move |s: &mut State| {
            control::flip(s, |slice| &mut slice.open_groups, &toggled);
        })
        .on_secondary_press(move |s: &mut State, at, _| menus::open_at(s, target.clone(), at))
        .child(clock(s, k, &event.created_at, key))
        .child(icon(k, &kind))
        .child(rune::icon(&icons::USERS, 13.0).color(k.c.icon_base))
        .child(text(who).font(k.ty.ui).color(k.c.text_muted).truncate().grow(1.0).w(0.0))
        .child(text(label(&kind)).font(k.ty.small).color(k.c.text_faint).truncate())
        .child(row().w(56.0).child(spacer()).child(rune::icon(chevron, 14.0).color(k.c.icon_faint)))
}

/// One person of an open group.
pub fn member(s: &State, k: &Kit, at: usize, index: usize, member: usize) -> El {
    let Some(session) = s.features.sessions.sessions.get(at) else { return el() };
    let Some(event) = session.events.get(index) else { return el() };
    let Some(who) = model::members(event).into_iter().nth(member) else { return el() };
    let kind = event.type_.clone();
    let key = format!("{}|{index}|{member}", model::session_key(session));
    let spent = if kind == "LeftGroup" {
        model::duration_of(&model::durations(session).0, &who.user_id, &who.name)
    } else {
        0
    };
    let row = line(k, format!("sessions-member-{key}"))
        .pl(42.0)
        .label(who.name.clone())
        .child(clock(s, k, &who.at, &key))
        .child(affinity(s, k, &who.user_id, format!("sessions-affinity-{key}")))
        .child(row_of(name(k, &who, format!("sessions-name-{key}"))))
        .child(duration(k, spent));
    person_menu(row, &who, &kind)
}

/// The videos of a visit, which can be folded away.
pub fn video_head(s: &State, k: &Kit, at: usize, count: usize) -> El {
    let Some(session) = s.features.sessions.sessions.get(at) else { return el() };
    let key = model::session_key(session);
    let hidden = s.features.sessions.videos_hidden.contains(&key);
    let title = format!("{} · {count}", i18n::display("view.game_log.sessions.videos"));
    let chevron = if hidden { &icons::CHEVRON_RIGHT } else { &icons::CHEVRON_DOWN };
    let toggled = key.clone();
    line(k, format!("sessions-videos-{key}"))
        .role("button")
        .label(title.clone())
        .on_press(move |s: &mut State| {
            control::flip(s, |slice| &mut slice.videos_hidden, &toggled);
        })
        .child(rune::icon(chevron, 14.0).color(k.c.icon_faint))
        .child(text(title).font(k.ty.small_medium).color(k.c.text_muted))
}

pub fn video_more(s: &State, k: &Kit, at: usize, count: usize) -> El {
    let Some(session) = s.features.sessions.sessions.get(at) else { return el() };
    let key = model::session_key(session);
    let title = if s.features.sessions.videos_all.contains(&key) {
        i18n::display("view.game_log.sessions.show_fewer_videos")
    } else {
        i18n::display_with(
            "view.game_log.sessions.show_all_videos",
            &[("count", &count.to_string())],
        )
    };
    let toggled = key.clone();
    line(k, format!("sessions-videos-more-{key}"))
        .role("button")
        .label(title.clone())
        .on_press(move |s: &mut State| {
            control::flip(s, |slice| &mut slice.videos_all, &toggled);
        })
        .child(text(title).font(k.ty.small).color(k.c.text_accent))
}

pub fn video(s: &State, k: &Kit, at: usize, index: usize) -> El {
    let Some(session) = s.features.sessions.sessions.get(at) else { return el() };
    let Some(event) = session.events.get(index) else { return el() };
    let text_of = |value: &Option<String>| value.clone().unwrap_or_default();
    let (url, title, id) =
        (text_of(&event.video_url), text_of(&event.video_name), text_of(&event.video_id));
    let shown = [&title, &url, &id]
        .into_iter()
        .find(|value| !value.is_empty())
        .cloned()
        .unwrap_or_else(|| i18n::display("view.game_log.sessions.unknown_video"));
    let link = model::video_link(&id, &title, &url);
    let key = format!("{}|{index}", model::session_key(session));
    let mut words = text(shown.clone())
        .key(format!("sessions-video-name-{key}"))
        .font(k.ty.ui)
        .color(k.c.text_base)
        .truncate()
        .shrink()
        .min_w(0.0)
        .help(shown.clone());
    if !link.is_empty() {
        let open = link.clone();
        words = words
            .role("link")
            .label(shown.clone())
            .radius(4.0)
            .hover_fill(k.c.hover)
            .on_press_tx(move |s: &mut State, tx| actions::open_link(s, &open, tx));
    }
    let copied = if url.is_empty() { shown.clone() } else { url };
    let target = Target::Video { link, copy: copied };
    let mut row = line(k, format!("sessions-video-{key}"))
        .label(shown)
        .on_secondary_press(move |s: &mut State, at, _| menus::open_at(s, target.clone(), at))
        .child(clock(s, k, &event.created_at, &key))
        .child(rune::icon(&icons::PLAY, 13.0).color(k.c.icon_faint))
        .child(row_of(words));
    if event.play_count.unwrap_or(0) > 1 {
        let count = event.play_count.unwrap_or(0).to_string();
        let badge = i18n::display_with("view.game_log.sessions.play_count", &[("count", &count)]);
        row = row.child(text(badge).font(k.ty.small_medium).color(k.c.text_muted));
    }
    let by = text_of(&event.display_name);
    if !by.is_empty() {
        let user = text_of(&event.user_id);
        let played = i18n::display_with("view.game_log.sessions.played_by", &[("name", &by)]);
        row = row.child(
            text(played.clone())
                .key(format!("sessions-video-by-{key}"))
                .role("button")
                .label(played)
                .font(k.ty.small)
                .color(k.c.text_muted)
                .truncate()
                .max_w(160.0)
                .shrink()
                .radius(4.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| actions::open_person(s, &user, &by, tx)),
        );
    }
    row
}
