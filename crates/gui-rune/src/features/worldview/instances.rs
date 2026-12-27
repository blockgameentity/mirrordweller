//! The rooms tab: filters, then one row per room with who is in it.

use rune::{El, col, row, text};
use rune_kit::Kit;
use serde_json::Value;

use super::instances_model::{Detail, Row, capacity, key, languages, occupants, passes};
use super::model::World;
use super::widgets::{caption, date_time, note};
use super::instance_data;
use crate::i18n;
use crate::location::parse_location;
use crate::ui::detail::row_button;
use crate::ui::{location_flag, plain_line};
use crate::state::State;

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World) -> El {
    let wv = &s.features.worldview;
    let listed = instance_data::listed(s);
    let body = col().key("world-rooms").w_full().gap(4.0).child(super::filters::view(s, k, layer, world, &listed));

    if listed.is_empty() {
        return body
            .child(note(k, &i18n::display("dialog.world.empty.no_public_or_group_instances_are_currently_listed")));
    }
    let shown: Vec<&Row> = listed
        .iter()
        .filter(|row| passes(&wv.rooms.filters, world, row, wv.rooms.details.get(&row.location)))
        .collect();
    if shown.is_empty() {
        return body.child(note(k, &i18n::display("dialog.world.instances.filter_no_match")));
    }
    let width = crate::shell::detail_width(s);
    let columns = crate::ui::flow::across(width, 420.0);
    let cells = shown.into_iter().enumerate().map(|(at, room)| {
        let block = block(s, k, layer, world, room);
        // A line parts a room from the one above it.
        if at < columns { block } else { block.border_sides([1.0, 0.0, 0.0, 0.0], k.c.border_muted) }
    });
    let cells = cells.collect();
    body.child(crate::ui::flow::tiles(width, 420.0, cells))
}

fn access(location: &str) -> String {
    crate::accesstype::name(&parse_location(location).access_type_name)
}

fn names(ids: &[String], known: &[(String, String)]) -> Vec<String> {
    ids.iter()
        .filter_map(|id| known.iter().find(|(it, _)| it == id).map(|(_, name)| name.clone()))
        .collect()
}

/// The group that owns the room, as VRChat described it.
pub fn group<'a>(s: &'a State, location: &str) -> Option<&'a Value> {
    let id = parse_location(location).group_id?;
    s.features.worldview.rooms.groups.get(&id)
}

/// Whether my role in the room's group grants `permission`.
pub fn allowed(s: &State, location: &str, permission: &str) -> bool {
    group(s, location)
        .and_then(|group| group.pointer("/myMember/permissions"))
        .and_then(Value::as_array)
        .is_some_and(|list| list.iter().filter_map(Value::as_str).any(|it| it == "*" || it == permission))
}

fn title(s: &State, location: &str, detail: Option<&Detail>) -> String {
    let parsed = parse_location(location);
    let name = detail.map(|it| it.text("displayName")).filter(|name| !name.is_empty());
    let name = name.map_or_else(|| format!("{} #{}", access(location), parsed.instance_name), str::to_owned);
    let group = group(s, location).and_then(|group| group["name"].as_str());
    match group {
        // Many groups give their room their own name, or one with it in.
        Some(group) if !name.contains(group) => format!("{name} · {group}"),
        _ => name,
    }
}

fn summary(world: &World, room: &Row, detail: Option<&Detail>) -> String {
    let mut parts = vec![format!("{}/{}", occupants(room, detail), capacity(world, detail))];
    if !room.friends.is_empty() {
        parts.push(i18n::plural("ui.sessions.friends_count", room.friends.len()));
    }
    if let Some(queue) = detail.and_then(|it| it.number("queueSize")).filter(|n| *n > 0) {
        parts.push(i18n::t("ui.worldview.queued", "{n} queued").replace("{n}", &queue.to_string()));
    }
    if detail.is_some_and(Detail::closed) {
        parts.push(i18n::display("dialog.world.instances.closed"));
    }
    parts.join(" · ")
}

/// What the room is: visited, its category, its vibes.
fn labels(s: &State, room: &Row, detail: Option<&Detail>) -> Vec<String> {
    let wv = &s.features.worldview;
    let here = key(&room.location);
    let mut labels = Vec::new();
    if room.current {
        labels.push(i18n::display("side_panel.you_are_here"));
    } else if wv.personal.visits.iter().any(|visit| key(&visit.location) == here) {
        labels.push(i18n::t("ui.worldview.visited", "Visited"));
    }
    if let Some(detail) = detail {
        labels.extend(names(&[detail.text("categoryId").to_owned()], &wv.rooms.categories));
        labels.extend(names(&detail.strings("vibeIds"), &wv.rooms.vibes));
    }
    labels
}

/// What its owner wrote, unless they only copied the world's own words.
fn own_words(world: &World, detail: Option<&Detail>) -> Option<String> {
    let words = plain_line(detail?.text("description"));
    (!words.is_empty() && !plain_line(&world.description).contains(&words)).then_some(words)
}

fn block(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World, room: &Row) -> El {
    let wv = &s.features.worldview;
    let detail = wv.rooms.details.get(&room.location);
    let location = room.location.clone();
    let closed = detail.is_some_and(Detail::closed);
    let name = text(title(s, &location, detail))
        .font(k.ty.ui_medium)
        .color(if closed { k.c.text_muted } else { k.c.text_base })
        .truncate()
        .grow(1.0)
        .w(0.0);
    let region = location_flag(k, &location);
    let adults = parse_location(&location).age_gate || detail.is_some_and(|it| it.flag("ageGate"));
    let age = adults.then(|| crate::ui::age_mark(k, format!("room-age-{location}")));
    let about = col()
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .child(row().w_full().gap(6.0).items_center().children(region).child(name))
        .child(row().w_full().gap(6.0).items_center().children(age).child(note(k, &summary(world, room, detail)).shrink()));
    let target = location.clone();
    let join = row_button(
        k,
        format!("join-{location}"),
        i18n::display("component.instance_action_bar.join"),
        move |s, tx| crate::features::invites::launch(s, &target, tx),
    );
    let head = row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(about)
        .child(join)
        .child(super::room_menu::build(s, k, layer, room, detail));
    let mut block = col()
        .key(format!("room-{location}"))
        .w_full()
        .gap(6.0)
        .py(10.0)
        .child(head)
        .children(crate::ui::tags_and_flags(k, &labels(s, room, detail), &languages(room, detail)).map(|it| it.key("labels")))
        .children(own_words(world, detail).map(|words| note(k, &words).key("words")))
        .children(super::room_people::view(s, k, room, detail).map(|it| it.key("people")));
    if wv.rooms.open.contains(&location) {
        block = block.child(facts(s, k, room, detail));
    }
    crate::ui::right_click(block, super::room_menu::key(&location))
}

fn facts(s: &State, k: &Kit, room: &Row, detail: Option<&Detail>) -> El {
    let mut facts = col().w_full().gap(2.0).child(caption(k, &room.location));
    let Some(detail) = detail else {
        return facts.child(note(k, &i18n::display("common.loading")));
    };
    if detail.closed() {
        let at = date_time(detail.text("closedAt"));
        facts = facts.child(note(k, &format!("{} {at}", i18n::display("dialog.instance.label.closed_at"))));
    }
    let platforms = &detail.raw["platforms"];
    let counts: Vec<String> = [("standalonewindows", "PC"), ("android", "Android"), ("ios", "iOS")]
        .iter()
        .filter_map(|(key, label)| platforms[*key].as_i64().map(|n| i18n::labelled(label, n)))
        .collect();
    if !counts.is_empty() {
        facts = facts.child(note(k, &counts.join(" · ")));
    }
    if let Some(version) = detail.number("gameServerVersion") {
        facts = facts.child(note(k, &format!("{} {version}", i18n::display("dialog.instance.label.game_version"))));
    }
    if detail.flag("queueEnabled") {
        facts = facts.child(note(k, &i18n::display("dialog.instance.label.instance_queuing_enabled")));
    }
    let disabled = detail.strings("$disabledContentSettings");
    let disabled = if disabled.is_empty() { detail.strings("disabledContentSettings") } else { disabled };
    if !disabled.is_empty() {
        let label = i18n::display("dialog.instance.label.disabled_content");
        facts = facts.child(note(k, &i18n::labelled(&label, disabled.join(", "))));
    }
    let arrivals = room.friends.iter().filter_map(|id| crate::shell::dwell_since(s, id, &room.location));
    if let Some(since) = arrivals.min() {
        let open = i18n::duration::text(chrono::Utc::now().timestamp_millis() - since);
        facts = facts.child(note(k, &i18n::display_with("dialog.instance.label.open_for_at_least", &[("duration", &open)])));
    }
    facts
}

