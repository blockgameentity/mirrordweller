//! Drawing "Friends by place".

use std::borrow::Cow;
use std::rc::Rc;

use rune::{El, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

use super::rows::{self, Entry, Item, Place};
use super::people::{chip, person};
use super::{Target, menu, toolbar};
use crate::entitydialog::Kind;
use crate::features::now::info::{now_ms, world_name};
use crate::features::now::parts::{icon_button, inspect, picture, press_at};
use crate::ui::region_badge;
use crate::features::now::prefs::Density;
use crate::features::now::{join, labels};
use crate::features::worldview::hover_card;
use crate::i18n;
use crate::location::parse_location;
use crate::state::{Route, State};
use crate::ui::{self, icons};

/// How tall a place's picture and a person without one are, smallest first. A card
/// grows with the friends in it.
const SIZES: [(f32, f32); 4] = [(32.0, 28.0), (60.0, 42.0), (88.0, 50.0), (120.0, 60.0)];
/// The title bar, the tabs, the page's bar and the status bar.
const CHROME: f32 = 190.0;

/// The chosen size, or the largest above it at which everybody still fits on the
/// page. Dense stays dense.
fn sizes(density: Density, items: &[Item], window: f32) -> (f32, f32) {
    let least = match density {
        Density::Dense => return SIZES[0],
        Density::Compact => 1,
        Density::Standard => 2,
    };
    let tall = |(picture, person): (f32, f32)| -> f32 {
        items
            .iter()
            .map(|item| match item {
                Item::Heading { .. } => 30.0,
                Item::World { .. } => 48.0,
                Item::Places { .. } => picture + 28.0,
                Item::People { .. } => person,
            })
            .sum()
    };
    let fits = SIZES[least..].iter().rev().copied().find(|size| tall(*size) <= window - CHROME);
    fits.unwrap_or(SIZES[least])
}

/// How wide the column of latest activity is, on a page with room for one.
fn latest_width(s: &State) -> f32 {
    match crate::shell::page_width(s) {
        page if page < 1080.0 => 0.0,
        page if page < 1700.0 => 320.0,
        _ => 400.0,
    }
}

/// The width the places have.
pub fn width(s: &State) -> f32 {
    crate::shell::page_width(s) - latest_width(s)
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
    let bar = toolbar::bar(s, k, layer, width(s)).pt(10.0);
    let places = ui::page("now-places", Some(bar), col().child(content.grow(1.0).min_h(0.0)).children(menu));
    let beside = latest_width(s);
    if beside <= 0.0 {
        return places;
    }
    row()
        .w_full()
        .h_full()
        .min_h(0.0)
        .items_stretch()
        .child(places.grow(1.0).w(0.0).min_w(0.0))
        .child(
            col()
                .w(beside)
                .min_h(0.0)
                .pt(8.0)
                .border_sides([0.0, 0.0, 0.0, 1.0], k.c.border_muted)
                .child(crate::features::feed::latest::build(s, k)),
        )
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
    let (height, person) = sizes(s.features.now.prefs.density, &items, crate::shell::window_height(s));
    let (keys, drawn) = (Rc::clone(&items), Rc::clone(&items));
    ui::rows(
        "now-places-list",
        items.len(),
        height,
        move |_: &State, at| Cow::Owned(keys.get(at).map(Item::key).unwrap_or_default().to_owned()),
        move |s: &State, at| match drawn.get(at) {
            Some(item) => draw(s, &ui::kit(s), item, height, person),
            None => el(),
        },
    )
}

/// With this few friends in a place, their status fits beside their names.
const ROOMY: usize = 2;

fn line(height: f32) -> El {
    row().w_full().h(height).px(12.0).gap(10.0).items_center()
}

fn draw(s: &State, k: &Kit, item: &Item, height: f32, person_height: f32) -> El {
    match item {
        Item::Heading { key, title, count, collapse } => {
            heading(k, key, title, *count, *collapse)
        }
        Item::World { world_id, instances } => world_heading(s, k, world_id, *instances, 48.0),
        Item::Places { places, across, .. } => {
            let cells = places.iter().map(|place| instance(s, k, place, height, *across)).collect();
            side_by_side(cells, *across, true)
        }
        Item::People { friends, across, .. } => {
            let cells = friends.iter().map(|friend| person(s, k, friend, person_height)).collect();
            side_by_side(cells, *across, false)
        }
    }
}

/// Cells of one line in equal columns; a short line leaves its last ones empty.
fn side_by_side(cells: Vec<El>, across: usize, cards: bool) -> El {
    let blank = across.saturating_sub(cells.len());
    row()
        .w_full()
        .gap(8.0)
        .pb(if cards { 8.0 } else { 0.0 })
        .items_stretch()
        // Wrapped, or a cell's own padding would push it out of line with the row above.
        .children(cells.into_iter().map(|cell| col().grow(1.0).w(0.0).min_w(0.0)
            .child(if cards { cell.w_full().grow(1.0) } else { cell.w_full() })))
        .children((0..blank).map(|_| el().grow(1.0).w(0.0)))
}

fn heading(k: &Kit, key: &str, title: &str, count: usize, collapse: Option<bool>) -> El {
    let mut head = row()
        .w_full()
        .px(12.0)
        .pt(10.0)
        .pb(4.0)
        .gap(6.0)
        .items_center()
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
    let head = line(height)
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
        }));
    hover_card(head, &format!("world-{world_id}"), world_id)
}

fn picture_width(height: f32) -> f32 {
    ((height - 8.0) * 4.0 / 3.0).round()
}

fn faint(k: &Kit, value: String) -> Option<El> {
    (!value.is_empty()).then(|| text(value).font(k.ty.small).color(k.c.text_faint))
}

/// What the space around the words takes of a card, and the buttons of a flat one.
const CARD_REST: f32 = 44.0;
const BUTTONS: f32 = 140.0;

fn instance(s: &State, k: &Kit, place: &Place, height: f32, across: usize) -> El {
    let Place { key, location, friends, here, in_world } = place;
    let (here, in_world) = (*here, *in_world);
    let parsed = parse_location(location);
    let record = friends
        .first()
        .and_then(|friend| s.store.roster.friends.get(&friend.id))
        .map(|friend| &*friend.extra);
    let name = world_name(s, location, record);
    let dense = height < 40.0;
    // A chip never leaves its card, however much its friend has to say.
    let taken = CARD_REST + if dense { BUTTONS } else { 0.0 };
    let room = (width(s) / across.max(1) as f32 - height * 1.5 - taken).max(120.0);
    let small = height < 80.0;
    let (users, capacity) = labels::population(s, location);
    let full = matches!((users, capacity), (Some(users), Some(capacity)) if users >= capacity);
    let (world, title) = (location.to_owned(), name.clone());
    // Names give way, so the count and access beside them are never cut.
    let world_link = row()
        .shrink()
        .min_w(0.0)
        .key(format!("{key}-world"))
        .role("button")
        .label(name.clone())
        .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::World, &world, &title, tx))
        .child(text(name.clone()).font(if small { k.ty.ui_medium } else { k.ty.body_medium }).color(k.c.text_base).truncate().shrink().min_w(0.0));
    let group = labels::group(s, location).zip(parsed.group_id.clone()).map(|(name, id)| {
        let title = name.clone();
        row()
            .shrink()
            .min_w(0.0)
            .key(format!("{key}-group"))
            .role("button")
            .label(name.clone())
            .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::Group, &id, &title, tx))
            .child(text(name).font(k.ty.small).color(k.c.text_muted).truncate().shrink().min_w(0.0))
    });
    let count = users.is_some().then(|| {
        let color = if full { k.c.warning.fg } else { k.c.text_muted };
        text(labels::count_text(users, capacity)).font(k.ty.small).color(color)
    });
    let title = row()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .items_center()
        .children((!in_world).then(|| hover_card(world_link, &format!("{key}-world"), &parsed.world_id)))
        // The button to my instance says it already, where there is little room.
        .children((here && in_world).then(|| {
            text(i18n::display("side_panel.you_are_here"))
                .font(k.ty.small_medium)
                .color(k.c.text_accent)
        }));
    let meta = row()
        .min_w(0.0)
        .gap(8.0)
        .items_center()
        .clip_rounded(0.0)
        .children(count)
        .children(faint(k, labels::access(location)))
        .children(region_badge(k, labels::region(location)))
        .children(labels::age_gated(location).then(|| {
            text("18+").font(k.ty.small_medium).color(k.c.warning.fg)
        }))
        .children(labels::visited(s, location, now_ms()).and_then(|ago| faint(k, ago)))
        .children(group);
    let people = row()
        .w_full()
        .gap(2.0)
        .items_center()
        .flex_wrap()
        .children(friends.iter().map(|friend| chip(s, k, location, friend, friends.len() <= ROOMY && room > 260.0).max_w(room)));
    let menu_at = location.to_owned();
    let more = icon_button(
        k,
        &format!("{key}-more"),
        &icons::ELLIPSIS,
        &i18n::display("accessibility.more"),
        move |s, tx| {
            let at = press_at(tx);
            s.features.now.places.menu = Some((Target::Instance(menu_at.clone()), at));
        },
    );
    let buttons = row().gap(4.0).items_center().children(action(s, k, key, location, friends, here)).child(more);
    // The buttons stand beside the title only, so the friends have the lines below.
    let body = if dense {
        let words = row().w_full().gap(8.0).items_center().child(title.shrink().w(180.0)).child(meta.shrink()).child(people.grow(1.0).w(0.0));
        row().gap(8.0).items_start().child(words.grow(1.0).w(0.0)).child(buttons)
    } else {
        let gap = if small { 1.0 } else { 3.0 };
        let words = col().grow(1.0).w(0.0).gap(gap).child(title).child(meta);
        col().gap(gap).child(row().w_full().gap(8.0).items_start().child(words).child(buttons)).child(people)
    };
    let url = s.features.now.info.world(&parsed.world_id).map_or("", |w| w.thumbnail.as_str());
    let secondary = location.to_owned();
    let (opened, opened_name) = (location.to_owned(), name);
    row()
        .key(format!("{key}-card"))
        .w_full()
        .px(if dense { 6.0 } else { 8.0 })
        .py(if dense { 3.0 } else { 8.0 })
        .gap(12.0)
        .items_start()
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        .hover_fill(k.c.hover)
        // All of the card opens the world, not only its name.
        .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::World, &opened, &opened_name, tx))
        .on_secondary_press(move |s: &mut State, at, _| {
            s.features.now.places.menu = Some((Target::Instance(secondary.clone()), at));
        })
        .children((!in_world).then(|| picture(s, k, url, (height * 1.5).round(), height)))
        .child(body.grow(1.0).w(0.0).clip_rounded(0.0))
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
    let ask = button(labels::request_invite("dialog.user.actions.request_invite"))
        .on_press(move |s: &mut State| join::request_invite(s, &id, &name));
    Some(ask.build(k).key(format!("{key}-ask")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_friends_are_drawn_larger_and_many_at_the_chosen_size() {
        let line = |at: usize| Item::People { key: at.to_string(), friends: Vec::new(), across: 1 };
        let (few, many): (Vec<_>, Vec<_>) = ((0..3).map(line).collect(), (0..90).map(line).collect());
        assert_eq!(sizes(Density::Compact, &few, 1000.0), SIZES[3]);
        assert_eq!(sizes(Density::Compact, &many, 1000.0), SIZES[1]);
        assert_eq!(sizes(Density::Standard, &many, 1000.0), SIZES[2]);
        assert_eq!(sizes(Density::Dense, &few, 1000.0), SIZES[0]);
    }
}
