//! The rooms tab: filters, then one block per room with who is in it.

use rune::{El, col, row, text};
use rune_kit::{Kit, Menu, MenuItem};
use serde_json::Value;
use vrcx_0_application::game::InstanceLaunchMode;

use super::instances_model::{Detail, Row, capacity, languages, occupants, passes};
use super::model::{World, duration};
use super::widgets::{caption, date_time, note, small, tag};
use super::{actions, edit, instance_actions, instance_data};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::location::parse_location;
use crate::shell::{pin_world_rooms, unpin_world_rooms, world_rooms_pinned};

use crate::state::State;

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World) -> El {
    let wv = &s.features.worldview;
    let listed = instance_data::listed(s);
    let mut body = col().key("world-rooms").w_full().gap(8.0);
    body = body.child(pin(s, k, world)).child(super::filters::view(s, k, layer, &listed));

    if listed.is_empty() {
        return body
            .child(note(k, &i18n::display("dialog.world.empty.no_active_instances")))
            .child(note(k, &i18n::display("dialog.world.empty.no_public_or_group_instances_are_currently_listed")));
    }
    let shown: Vec<&Row> = listed
        .iter()
        .filter(|row| passes(&wv.rooms.filters, world, row, wv.rooms.details.get(&row.location)))
        .collect();
    if shown.is_empty() {
        return body.child(note(k, &i18n::display("dialog.world.instances.filter_no_match")));
    }
    let cells = shown.into_iter().map(|room| block(s, k, layer, world, room)).collect();
    body.child(crate::ui::flow::tiles(crate::shell::detail_width(s), 420.0, cells))
}

/// Keeps this world's rooms as a tab of the side panel, or stops.
fn pin(s: &State, k: &Kit, world: &World) -> El {
    let pinned = world_rooms_pinned(s, &world.id);
    let label = i18n::display(if pinned {
        "dialog.world.instances.unpin_from_sidebar"
    } else {
        "dialog.world.instances.pin_to_sidebar"
    });
    let (id, name) = (world.id.clone(), world.name.clone());
    row().ml(-10.0).child(small(k, "world-pin", label, move |s, _| {
        let said = if pinned {
            unpin_world_rooms(s, &id);
            "dialog.world.instances.unpinned_from_sidebar"
        } else {
            pin_world_rooms(s, &id, &name);
            "dialog.world.instances.pinned_to_sidebar"
        };
        s.ui.toasts.success(i18n::display(said));
    }))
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

fn supporter(s: &State) -> bool {
    s.store.session.as_ref().is_some_and(|session| {
        session.user["$isVRCPlus"].as_bool() == Some(true)
            || session.user["tags"]
                .as_array()
                .is_some_and(|tags| tags.iter().any(|tag| tag.as_str() == Some("system_supporter")))
    })
}

fn title(s: &State, location: &str, detail: Option<&Detail>) -> String {
    let parsed = parse_location(location);
    let region = parsed.region.to_uppercase();
    let name = detail.map(|it| it.text("displayName")).filter(|name| !name.is_empty());
    let name = name.map_or_else(|| format!("{} #{}", access(location), parsed.instance_name), str::to_owned);
    let group = group(s, location).and_then(|group| group["name"].as_str());
    let name = match group {
        Some(group) => format!("{name} · {group}"),
        None => name,
    };
    if region.is_empty() { name } else { format!("{region} · {name}") }
}

fn summary(world: &World, room: &Row, detail: Option<&Detail>) -> String {
    let mut parts = vec![format!("{}/{}", occupants(room, detail), capacity(world, detail))];
    if !room.friends.is_empty() {
        parts.push(i18n::plural("ui.sessions.friends_count", room.friends.len()));
    }
    if let Some(queue) = detail.and_then(|it| it.number("queueSize")).filter(|n| *n > 0) {
        parts.push(i18n::t("ui.worldview.queued", "{n} queued").replace("{n}", &queue.to_string()));
    }
    if parse_location(&room.location).age_gate || detail.is_some_and(|it| it.flag("ageGate")) {
        parts.push("18+".into());
    }
    if detail.is_some_and(Detail::closed) {
        parts.push(i18n::display("dialog.world.instances.closed"));
    }
    parts.join(" · ")
}

fn block(s: &State, k: &Kit, layer: &mut Vec<El>, world: &World, room: &Row) -> El {
    let wv = &s.features.worldview;
    let detail = wv.rooms.details.get(&room.location);
    let location = room.location.clone();
    let closed = detail.is_some_and(Detail::closed);
    let mut block = col()
        .key(format!("room-{location}"))
        .w_full()
        .gap(4.0)
        .py(8.0)
        .border(1.0, k.c.border_muted)
        .radius(8.0)
        .px(8.0);
    block = block.child(
        text(title(s, &location, detail))
            .font(k.ty.ui_medium)
            .color(if closed { k.c.text_muted } else { k.c.text_base })
            .wrap()
            .w_full(),
    );
    block = block.child(note(k, &summary(world, room, detail)));
    let mut badges = Vec::new();
    if room.current {
        badges.push(i18n::display("side_panel.you_are_here"));
    } else if wv.personal.visits.iter().any(|visit| super::instances_model::key(&visit.location) == super::instances_model::key(&location)) {
        badges.push(i18n::t("ui.worldview.visited", "Visited"));
    }
    if let Some(detail) = detail {
        badges.extend(names(&[detail.text("categoryId").to_owned()], &wv.rooms.categories));
        badges.extend(names(&detail.strings("vibeIds"), &wv.rooms.vibes));
    }
    badges.extend(languages(room, detail).iter().map(|code| crate::trust::language_display_name(code)));
    if !badges.is_empty() {
        block = block.child(row().w_full().flex_wrap().gap(4.0).children(badges.iter().map(|it| tag(k, it))));
    }
    if let Some(description) = detail.map(|it| it.text("description")).filter(|text| !text.is_empty()) {
        block = block.child(note(k, description));
    }
    block = block.child(people(s, k, room, detail));
    if wv.rooms.open.contains(&location) {
        block = block.child(facts(s, k, room, detail));
    }
    block.child(row_actions(s, k, layer, room, detail))
}

fn since(s: &State, user: &str, location: &str) -> Option<String> {
    let (at, since) = s.features.worldview.rooms.times.get(user)?;
    if at != "traveling" && super::instances_model::key(at) != super::instances_model::key(location) {

        return None;
    }
    let now = chrono::Utc::now().timestamp_millis();
    Some(duration(now - since))
}

/// Friends, me and whoever made the room.
fn people(s: &State, k: &Kit, room: &Row, detail: Option<&Detail>) -> El {
    let rooms = &s.features.worldview.rooms;
    let owner = detail.map(|it| it.text("ownerId").to_owned()).filter(|id| !id.is_empty());
    let owner = owner.or_else(|| parse_location(&room.location).user_id);
    let mut people: Vec<(String, String)> = room
        .friends
        .iter()
        .filter_map(|id| s.store.roster.friends.get(id))
        .map(|friend| (friend.id.clone(), friend.name.clone()))
        .collect();
    if room.current {
        if let Some(session) = &s.store.session {
            people.push((s.store.me().to_owned(), session.display_name.clone()));
        }
        for (id, name) in &rooms.present {
            if owner.as_ref() == Some(id) && people.iter().all(|(it, _)| it != id) {
                people.push((id.clone(), name.clone()));
            }
        }
    }
    let creator = owner.as_ref().filter(|id| people.iter().all(|(it, _)| it != *id));
    let named = creator.and_then(|id| Some((id, rooms.creators.get(id).filter(|name| !name.is_empty())?)));
    if let Some((id, name)) = named {
        people.push((id.clone(), name.clone()));
    }

    let mut list = row().w_full().flex_wrap().gap(4.0);
    for (id, name) in people {

        let creator = owner.as_deref() == Some(id.as_str());
        let mut label = name.clone();
        if creator {
            label = format!("{label} · {}", i18n::display("dialog.world.instances.instance_creator"));
        }
        if s.store.roster.friends.get(&id).and_then(instance_data::destination).is_some() {
            label = format!("{label} · {}", i18n::t("ui.worldview.travelling", "travelling"));
        }
        if let Some(time) = since(s, &id, &room.location) {

            label = format!("{label} · {time}");
        }
        list = list.child(small(k, format!("person-{}-{id}", room.location), label, move |s, tx| {
            crate::shell::inspect(s, Kind::User, &id, &name, tx);
        }));
    }
    list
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
        .filter_map(|(key, label)| platforms[*key].as_i64().map(|n| format!("{label}: {n}")))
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
        facts = facts.child(note(k, &format!("{label}: {}", disabled.join(", "))));
    }
    if let Some((_, since)) = s.features.worldview.rooms.times.values().filter(|(at, _)| {
        super::instances_model::key(at) == super::instances_model::key(&room.location)
    }).min_by_key(|(_, since)| *since) {
        let open = duration(chrono::Utc::now().timestamp_millis() - since);
        facts = facts.child(note(k, &i18n::display_with("dialog.instance.label.open_for_at_least", &[("duration", &open)])));
    }
    facts
}

fn row_actions(s: &State, k: &Kit, layer: &mut Vec<El>, room: &Row, detail: Option<&Detail>) -> El {
    let location = room.location.clone();
    let key = |name: &str| format!("{name}-{}", room.location);
    let mut bar = row().w_full().flex_wrap().gap(4.0).items_center();
    let target = location.clone();
    bar = bar.child(small(k, key("join"), i18n::display("component.instance_action_bar.join"), move |s, tx| {
        crate::features::invites::launch(s, &target, tx);
    }));
    if s.store.connection.game_running {
        let target = location.clone();
        bar = bar.child(small(k, key("open"), i18n::display("dialog.instance.action.open_in_game"), move |s, _| {
            instance_actions::launch(s, &target, InstanceLaunchMode::OpenOnly);
        }));
    }
    let target = location.clone();
    bar = bar.child(small(k, key("self-invite"), i18n::display("dialog.instance.label.self_invite"), move |s, _| {
        instance_actions::launch(s, &target, InstanceLaunchMode::SelfInviteOnly);
    }));
    bar.child(menu(s, k, layer, room, detail))
}

fn menu(s: &State, k: &Kit, layer: &mut Vec<El>, room: &Row, detail: Option<&Detail>) -> El {
    let location = room.location.clone();
    let id = format!("room-menu-{location}");
    let toggle = id.clone();
    let trigger = small(k, format!("{id}-button"), i18n::display("accessibility.more"), move |s, _| {
        s.ui.toggle(&toggle);
    });
    let item = |label: String, act: fn(&mut State, String, &mut rune::Tx)| {
        let target = location.clone();
        MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
            s.ui.open = None;
            act(s, target.clone(), tx);
        })
    };
    let owner = detail.map(|it| it.text("ownerId").to_owned()).filter(|id| !id.is_empty());
    let mine = owner.or_else(|| parse_location(&location).user_id).is_some_and(|id| id == s.store.me());
    let folded = s.features.worldview.rooms.open.contains(&location);
    let details = if folded {
        i18n::t("ui.worldview.hide_details", "Hide details")
    } else {
        i18n::display("common.actions.view_details")
    };
    let mut menu = Menu::new(id.clone())
        .trigger(trigger)
        .open(s.ui.is_open(&id))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(item(details, |s, location, _| {
            let open = &mut s.features.worldview.rooms.open;
            if !open.remove(&location) {
                open.insert(location);
            }
        }))
        .item(item(i18n::display("dialog.user.info.refresh_instance_info"), |s, location, _| {
            instance_actions::refresh(s, location);
        }))
        .item(item(i18n::display("dialog.world.info.copy_url"), |s, location, tx| {
            let parsed = parse_location(&location);
            let url = crate::vrchatweburls::launch_url(crate::vrchatweburls::LaunchUrl {
                world_id: &parsed.world_id,
                instance_id: &parsed.instance_id,
                short_name: &parsed.short_name,
            });
            actions::copy(s, tx, &url, "dialog.world.success.instance_url_copied");
        }))
        .item(item(i18n::display("dialog.world.actions.show_previous_instances"), |s, _, tx| {
            let wv = &s.features.worldview;
            let (id, name) = (wv.id.clone(), wv.world.as_ref().map(|w| w.name.clone()).unwrap_or_default());
            crate::features::invites::previous_instances(s, Kind::World, &id, &name, tx);
        }));
    // With the game running the row already has "Open in game" as a button.
    let entries = crate::features::invites::launch_menu(s, k, &location);
    for entry in entries.into_iter().skip(usize::from(s.store.connection.game_running)) {
        menu = menu.item(entry);
    }
    if (mine && supporter(s)) || allowed(s, &location, "group-instance-manage") {
        menu = menu.item(item(i18n::display("component.instance_action_bar.rename.header"), |s, location, _| {
            edit::rename(s, location);
        }));
    }
    if allowed(s, &location, "group-instance-manage") && allowed(s, &location, "group-instance-calendar-link") {
        menu = menu.item(item(
            i18n::display("component.instance_action_bar.calendar_link.header"),
            |s, location, _| super::edit_event::calendar(s, location),
        ));
    }
    if (mine || allowed(s, &location, "group-instance-moderate")) && !detail.is_some_and(Detail::closed) {
        menu = menu.separator().item(
            item(i18n::display("dialog.instance.action.close_instance"), |s, location, _| {
                instance_actions::ask_close(s, location);
            })
            .danger(true),
        );
    }
    menu.build(k, layer)
}

