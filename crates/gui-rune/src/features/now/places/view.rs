//! Drawing "Friends by place".

use std::borrow::Cow;
use std::rc::Rc;

use rune::{El, col, el, icon, row, spacer, text};
use rune_kit::{Button, ButtonVariant, Kit};

use super::rows::{self, Entry, Item};
use super::{Target, menu, toolbar};
use crate::entitydialog::Kind;
use crate::features::now::info::{now_ms, world_name};
use crate::features::now::parts::{icon_button, inspect, picture, press_at};
use crate::features::now::prefs::Density;
use crate::features::now::{join, labels};
use crate::i18n;
use crate::location::parse_location;
use crate::state::{Route, State};
use crate::store::Friend;
use crate::ui::{self, icons};

/// The height every row of the list has.
fn row_height(density: Density) -> f32 {
    match density {
        Density::Standard => 68.0,
        Density::Compact => 56.0,
        Density::Dense => 42.0,
    }
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let load = &s.store.roster.load;
    let menu = menu::build(s, k, layer);
    let content = match ui::loading(k, load, |s: &mut State, tx| {
        crate::features::now::refresh(s, tx);
    })
    .filter(|_| s.store.roster.friends.is_empty())
    {
        Some(waiting) => waiting,
        None => list(s, k),
    };
    let bar = col().w_full().child(toolbar::view_bar(s, k, layer)).children(toolbar::chips(s, k));
    ui::page("now-places", Some(bar), col().child(content.grow(1.0).min_h(0.0)).children(menu))
}

fn list(s: &State, k: &Kit) -> El {
    let items = Rc::new(rows::items(s));
    if items.is_empty() {
        let searching = !s.features.now.places.search.text.as_str().trim().is_empty();
        let detail = if searching {
            i18n::t("ui.now.no_match", "Try another name, status or world.")
        } else {
            i18n::t("ui.now.no_friends_here", "Friends show up here as they come online.")
        };
        return ui::empty(
            k,
            &icons::USERS,
            &i18n::t("ui.now.nobody", "Nobody to show"),
            &detail,
            None,
        );
    }
    let height = row_height(s.features.now.prefs.density);
    let (keys, drawn) = (Rc::clone(&items), Rc::clone(&items));
    ui::rows(
        "now-places-list",
        items.len(),
        height,
        move |_: &State, at| Cow::Owned(keys.get(at).map(Item::key).unwrap_or_default().to_owned()),
        move |s: &State, at| match drawn.get(at) {
            Some(item) => draw(s, &ui::kit(s), item, height),
            None => el(),
        },
    )
}

fn line(height: f32) -> El {
    row().w_full().h(height).px(12.0).gap(10.0).items_center()
}

fn draw(s: &State, k: &Kit, item: &Item, height: f32) -> El {
    match item {
        Item::Heading { key, title, count, collapse } => {
            heading(k, key, title, *count, *collapse, height)
        }
        Item::World { world_id, instances } => world_heading(s, k, world_id, *instances, height),
        Item::Instance { key, location, friends, here, in_world } => {
            instance(s, k, key, location, friends, *here, *in_world, height)
        }
        Item::More { location, friends, .. } => line(height)
            .pl(if s.features.now.prefs.worlds_view { 12.0 } else { picture_width(height) + 22.0 })
            .clip_rounded(0.0)
            .children(friends.iter().map(|friend| chip(s, k, location, friend))),
        Item::People { friends, .. } => {
            let cells = friends.iter().map(|friend| person(s, k, friend, height));
            let spare = (friends.len() < 2).then(|| el().grow(1.0).w(0.0));
            row().w_full().h(height).gap(8.0).children(cells).children(spare)
        }
    }
}

fn heading(
    k: &Kit,
    key: &str,
    title: &str,
    count: usize,
    collapse: Option<bool>,
    height: f32,
) -> El {
    let mut head = row()
        .w_full()
        .h(height)
        .px(12.0)
        .pb(6.0)
        .gap(6.0)
        .items_end()
        .children(collapse.map(|folded| {
            let glyph = if folded { &icons::CHEVRON_RIGHT } else { &icons::CHEVRON_DOWN };
            icon(glyph, 14.0).color(k.c.icon_faint)
        }))
        .child(text(title.to_owned()).font(k.ty.small_medium).color(k.c.text_muted))
        .child(text(count.to_string()).font(k.ty.small).color(k.c.text_faint));
    if collapse.is_some() {
        let toggled = key.to_owned();
        head = head
            .key(format!("fold-{key}"))
            .role("button")
            .label(title.to_owned())
            .hover_fill(k.c.hover)
            .radius(6.0)
            .on_press(move |s: &mut State| {
                let folded = &mut s.features.now.places.collapsed;
                if !folded.remove(&toggled) {
                    folded.insert(toggled.clone());
                }
            });
    }
    head
}

fn world_heading(s: &State, k: &Kit, world_id: &str, instances: usize, height: f32) -> El {
    let name = world_name(s, world_id, None);
    let url = s.features.now.info.world(world_id).map_or("", |world| world.thumbnail.as_str());
    let (id, title) = (world_id.to_owned(), name.clone());
    line(height)
        .key(format!("world-{world_id}"))
        .role("button")
        .label(name.clone())
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::World, &id, &title, tx))
        .child(picture(s, k, url, picture_width(height), height - 8.0))
        .child(text(name).font(k.ty.body_medium).color(k.c.text_base).truncate())
        .children((instances > 1).then(|| {
            text(i18n::plural("view.friends_locations.world_instances", instances))
                .font(k.ty.small)
                .color(k.c.text_faint)
        }))
}

fn picture_width(height: f32) -> f32 {
    ((height - 8.0) * 4.0 / 3.0).round()
}

fn faint(k: &Kit, value: String) -> Option<El> {
    (!value.is_empty()).then(|| text(value).font(k.ty.small).color(k.c.text_faint))
}

#[allow(clippy::too_many_arguments)]
fn instance(
    s: &State,
    k: &Kit,
    key: &str,
    location: &str,
    friends: &[Entry],
    here: bool,
    in_world: bool,
    height: f32,
) -> El {
    let parsed = parse_location(location);
    let record = friends
        .first()
        .and_then(|friend| s.store.roster.friends.get(&friend.id))
        .map(|friend| &friend.extra);
    let name = world_name(s, location, record);
    let dense = s.features.now.prefs.density == Density::Dense;
    let (users, capacity) = labels::population(s, location);
    let full = matches!((users, capacity), (Some(users), Some(capacity)) if users >= capacity);
    let (world, title) = (location.to_owned(), name.clone());
    let world_link = el()
        .key(format!("{key}-world"))
        .role("button")
        .label(name.clone())
        .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::World, &world, &title, tx))
        .child(text(name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate());
    let group = labels::group(s, location).zip(parsed.group_id.clone()).map(|(name, id)| {
        let title = name.clone();
        el()
            .key(format!("{key}-group"))
            .role("button")
            .label(name.clone())
            .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::Group, &id, &title, tx))
            .child(text(name).font(k.ty.small).color(k.c.text_muted).truncate())
    });
    let meta = row()
        .gap(8.0)
        .items_center()
        .clip_rounded(0.0)
        .children((!in_world).then_some(world_link))
        .children(here.then(|| {
            text(i18n::display("side_panel.you_are_here"))
                .font(k.ty.small_medium)
                .color(k.c.text_accent)
        }))
        .children(faint(k, labels::access(location)))
        .children(faint(k, labels::region(location)))
        .children((users.is_some() || capacity.is_some()).then(|| {
            let color = if full { k.c.warning.fg } else { k.c.text_muted };
            text(labels::count_text(users, capacity)).font(k.ty.small).color(color)
        }))
        .children(labels::age_gated(location).then(|| {
            text("18+").font(k.ty.small_medium).color(k.c.warning.fg)
        }))
        .children(labels::visited(s, location, now_ms()).and_then(|ago| faint(k, ago)))
        .children(group);
    let people = row()
        .gap(2.0)
        .items_center()
        .clip_rounded(0.0)
        .children(friends.iter().map(|friend| chip(s, k, location, friend)));
    let body = if dense {
        row().gap(10.0).items_center().child(meta).child(people)
    } else {
        col().gap(2.0).child(meta).child(people)
    };
    let url = s.features.now.info.world(&parsed.world_id).map_or("", |w| w.thumbnail.as_str());
    let menu_at = location.to_owned();
    let secondary = location.to_owned();
    line(height)
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_secondary_press(move |s: &mut State, at, _| {
            s.features.now.places.menu = Some((Target::Instance(secondary.clone()), at));
        })
        .children((!in_world).then(|| picture(s, k, url, picture_width(height), height - 8.0)))
        .child(body.grow(1.0).w(0.0).clip_rounded(0.0))
        .children(action(s, k, key, location, friends, here))
        .child(icon_button(
            k,
            &format!("{key}-more"),
            &icons::ELLIPSIS,
            &i18n::display("accessibility.more"),
            move |s, tx| {
                let at = press_at(tx);
                s.features.now.places.menu = Some((Target::Instance(menu_at.clone()), at));
            },
        ))
}

/// The one thing people come for: get in, or ask to be let in.
fn action(
    s: &State,
    k: &Kit,
    key: &str,
    location: &str,
    friends: &[Entry],
    here: bool,
) -> Option<El> {
    let button = |label: String| Button::new(label).variant(ButtonVariant::Neutral);
    if here {
        let open = button(i18n::t("ui.now.my_instance", "My instance"))
            .on_press_tx(|s: &mut State, tx| crate::shell::go(s, Route::PlayerList, tx));
        return Some(open.build(k).key(format!("{key}-open")));
    }
    if join::can_join_here(s, location) {
        let location = location.to_owned();
        let join = button(i18n::display("component.instance_action_bar.join"))
            .on_press_tx(move |s: &mut State, tx| join::launch(s, &location, tx));
        return Some(join.build(k).key(format!("{key}-join")));
    }
    let friend = friends.first()?;
    let (id, name) = (friend.id.clone(), friend.name.clone());
    let ask = button(i18n::display("dialog.user.actions.request_invite"))
        .on_press(move |s: &mut State| join::request_invite(s, &id, &name));
    Some(ask.build(k).key(format!("{key}-ask")))
}

fn timer(since_ms: Option<i64>) -> String {
    since_ms.map(|since| labels::duration(now_ms() - since)).unwrap_or_default()
}

fn with_menu(element: El, id: &str) -> El {
    let id = id.to_owned();
    element.on_secondary_press(move |s: &mut State, at, _| {
        s.features.now.places.menu = Some((Target::Friend(id.clone()), at));
    })
}

/// A friend inside a place's line.
fn chip(s: &State, k: &Kit, location: &str, friend: &Entry) -> El {
    let Some(record) = s.store.roster.friends.get(&friend.id) else { return el() };
    let mut note = timer(friend.since_ms);
    if friend.leaving {
        note = i18n::display("side_panel.pending_offline");
    } else if friend.traveling {
        note = i18n::display("location.traveling");
    }
    let chip = ui::person_chip(s, k, record)
        .key(format!("chip-{location}-{}", friend.id))
        .children(friend.favorite.then(|| icon(&icons::STAR, 11.0).color(k.c.icon_faint)))
        .children(faint(k, note));
    with_menu(chip, &friend.id)
}

/// A friend who has no place to show: compact, two to a line.
fn person(s: &State, k: &Kit, friend: &Entry, height: f32) -> El {
    let Some(record) = s.store.roster.friends.get(&friend.id) else { return el().grow(1.0) };
    let dense = s.features.now.prefs.density == Density::Dense;
    let (id, name) = (friend.id.clone(), friend.name.clone());
    let cell = row()
        .key(format!("person-{}", friend.id))
        .role("button")
        .label(friend.name.clone())
        .grow(1.0)
        .w(0.0)
        .h(height)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::User, &id, &name, tx))
        .child(ui::avatar(s, k, record, (height - 14.0).min(34.0)))
        .child(names(k, record, friend, dense))
        .children(friend.favorite.then(|| icon(&icons::STAR, 11.0).color(k.c.icon_faint)))
        .child(spacer());
    with_menu(cell, &friend.id)
}

fn names(k: &Kit, record: &Friend, friend: &Entry, dense: bool) -> El {
    let note = if friend.leaving {
        i18n::display("side_panel.pending_offline")
    } else {
        friend.detail.clone()
    };
    col()
        .shrink()
        .min_w(0.0)
        .child(text(record.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate())
        .children((!dense && !note.is_empty()).then(|| {
            text(note).font(k.ty.small).color(k.c.text_muted).truncate()
        }))
}
