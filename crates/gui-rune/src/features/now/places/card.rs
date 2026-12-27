//! A place: the world, how full it is, who is in it and the way in.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

use super::rows::{Entry, Place};
use super::people::chip;
use super::view::width;
use super::Target;
use crate::entitydialog::Kind;
use crate::features::now::info::{now_ms, world_name};
use crate::features::now::parts::{icon_button, inspect, picture, press_at};
use crate::features::now::{join, labels};
use crate::features::worldview::hover_card_beside;
use crate::i18n;
use crate::location::parse_location;
use crate::state::{Route, State};
use crate::ui::{self, icons, location_flag};

/// With this few friends in a place, their status fits beside their names.
const ROOMY: usize = 2;

fn faint(k: &Kit, value: String) -> Option<El> {
    (!value.is_empty()).then(|| text(value).font(k.ty.small).color(k.c.text_faint))
}

/// What the space around the words takes of a card, and the buttons of a flat one.
const CARD_REST: f32 = 44.0;
const BUTTONS: f32 = 140.0;

pub fn instance(s: &State, k: &Kit, place: &Place, height: f32, across: usize) -> El {
    let Place { key, location, friends, here, in_world, room: open } = place;
    let (here, in_world) = (*here, *in_world);
    let parsed = parse_location(location);
    let record = friends
        .first()
        .and_then(|friend| s.store.roster.friends.get(&friend.id))
        .map(|friend| &*friend.extra);
    // A group's instance brings its own facts: nothing more is asked for it.
    let name = open.as_ref().map_or_else(|| world_name(s, location, record), |it| it.world.clone());
    let dense = height < 40.0;
    // A chip never leaves its card, however much its friend has to say.
    let taken = CARD_REST + if dense { BUTTONS } else { 0.0 };
    let room = (width(s) / across.max(1) as f32 - height * 1.5 - taken).max(120.0);
    let small = height < 80.0;
    let (users, capacity) = match open {
        Some(it) => (it.open.users.and_then(|n| i64::try_from(n).ok()), it.open.capacity.and_then(|n| i64::try_from(n).ok())),
        None => labels::population(s, location),
    };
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
    let icon = open.as_ref().map(|it| ui::group_icon(s, k, &it.icon, 16.0));
    let owner = open.as_ref().map(|it| it.group.clone()).or_else(|| labels::group(s, location));
    let group = owner.zip(parsed.group_id.clone()).map(|(name, id)| {
        let title = name.clone();
        row()
            .shrink()
            .min_w(0.0)
            .gap(6.0)
            .items_center()
            .radius(4.0)
            .hover_fill(k.c.hover)
            .key(format!("{key}-group"))
            .role("button")
            .label(name.clone())
            .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::Group, &id, &title, tx))
            .children(icon)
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
        .children((!in_world).then(|| hover_card_beside(world_link, &format!("{key}-world"), &parsed.world_id, &format!("{key}-card"))))
        // The button to my instance says it already, where there is little room.
        .children((here && in_world).then(|| {
            text(i18n::display("side_panel.you_are_here"))
                .font(k.ty.small_medium)
                .color(k.c.text_accent)
        }));
    let facts = row().min_w(0.0).items_center();
    let card_width = width(s) / across.max(1) as f32;
    let compact_phone = !dense && card_width > 0.0 && card_width < 460.0;
    // One line where rows are low, else as many as it takes: none is cut. A card without
    // friends has its buttons beside the facts, and a line to spare below them.
    let facts = if small && !(compact_phone && friends.is_empty()) { facts.clip_rounded(0.0) } else { facts.flex_wrap() };
    let meta = facts
        .gaps(2.0, 8.0)
        .children(count)
        .children(location_flag(k, location))
        // The number says the least, so a group's name has its room on a low card.
        .children(faint(k, if small && group.is_some() && open.is_none() { labels::kind(location) } else { labels::access(location) }))
        .children((labels::age_gated(location) || open.as_ref().is_some_and(|it| it.open.age_gated)).then(|| {
            crate::ui::age_mark(k, format!("place-age-{location}"))
        }))
        .children(labels::visited(s, location, now_ms()).and_then(|ago| faint(k, ago)));
    // A group's own instance is about the group, so that has a line to itself.
    let (meta, below) = match open {
        Some(_) => (meta, group),
        None => (meta.children(group), None),
    };
    let people = row()
        .w_full()
        .gap(2.0)
        .items_center()
        .flex_wrap()
        .children(friends.iter().map(|friend| chip(s, k, location, friend, friends.len() <= ROOMY && room > 260.0).max_w(room).shrink().min_w(0.0)));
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
    let known = s.features.now.info.world(&parsed.world_id).map_or("", |w| w.thumbnail.as_str());
    let url = open.as_ref().map_or(known, |it| it.open.picture.as_str());
    let secondary = location.to_owned();
    let (opened, opened_name) = (location.to_owned(), name);
    if compact_phone {
        let thumb_h = height.min(54.0);
        let thumb_w = (thumb_h * 4.0 / 3.0).round();
        let words = col().grow(1.0).w(0.0).min_w(0.0).gap(2.0).child(title).child(meta);
        // Beside the last friends, so the buttons seldom cost a line.
        let (beside, last) = if friends.is_empty() {
            (Some(buttons), None)
        } else {
            (None, Some(row().w_full().gap(8.0).items_end().child(people.grow(1.0).w(0.0)).child(buttons)))
        };
        let top = row()
            .w_full()
            .gap(10.0)
            .items_center()
            .children((!in_world).then(|| picture(s, k, url, thumb_w, thumb_h)))
            .child(words)
            .children(beside);
        return col()
            .key(format!("{key}-card"))
            .w_full()
            .px(10.0)
            .py(8.0)
            .gap(6.0)
            .radius(10.0)
            .border(1.0, k.c.border_muted)
            .hover_border(k.c.border_strong)
            .hover_fill(k.c.hover)
            .on_press_tx(move |s: &mut State, tx| inspect(s, Kind::World, &opened, &opened_name, tx))
            .on_secondary_press(move |s: &mut State, at, _| {
                s.features.now.places.menu = Some((Target::Instance(secondary.clone()), at));
            })
            .child(top)
            .children(below)
            .children(last);
    }
    // The buttons stand beside the title only, so the friends have the lines below.
    let body = if dense {
        let words = row().w_full().gap(8.0).items_center().child(title.shrink().w(180.0)).child(meta.shrink()).children(below).child(people.grow(1.0).w(0.0));
        row().gap(8.0).items_start().child(words.grow(1.0).w(0.0)).child(buttons)
    } else {
        let gap = if small { 1.0 } else { 3.0 };
        let words = col().grow(1.0).w(0.0).gap(gap).child(title).child(meta);
        let people = (!friends.is_empty()).then_some(people);
        col().gap(gap).child(row().w_full().gap(8.0).items_start().child(words).child(buttons)).children(below).children(people)
    };
    row()
        .key(format!("{key}-card"))
        .w_full()
        .px(if dense { 6.0 } else { 8.0 })
        .py(if dense { 3.0 } else { 8.0 })
        .gap(12.0)
        .items_start()
        .radius(10.0)
        .border(1.0, k.c.border_muted)
        .hover_border(k.c.border_strong)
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

