//! Drawing "Friends by place".

use std::borrow::Cow;
use std::rc::Rc;

use rune::{El, col, el, row, text};
use rune_kit::Kit;

use super::rows::Item;
use super::model::Segment;
use super::people::person;
use super::{menu, toolbar};
use crate::entitydialog::Kind;
use crate::features::now::info::world_name;
use crate::features::now::parts::{inspect, picture};
use crate::features::now::prefs::Density;
use crate::features::worldview::hover_card;
use crate::i18n;
use crate::state::State;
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

/// The width the places have.
pub fn width(s: &State) -> f32 {
    crate::shell::page_width(s)
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let load = &s.store.roster.load;
    let menu = menu::build(s, k, layer, false);
    let (items, counts, items_ver) = super::cache::cached_view(s);
    let content = match ui::loading(k, load, |s: &mut State, tx| {
        crate::features::now::refresh(s, tx);
    })
    .filter(|_| s.store.roster.friends.is_empty())
    {
        Some(waiting) => waiting,
        None => list(s, k, items, items_ver),
    };
    let bar = toolbar::bar(s, k, layer, width(s), counts).pt(10.0);
    ui::page("now-places", Some(bar.key("now-places-bar")), col().key("now-places-body").child(content.grow(1.0).min_h(0.0)).children(menu))
}

fn list(s: &State, k: &Kit, items: Rc<Vec<Item>>, items_ver: u64) -> El {
    if items.is_empty() {
        if s.features.now.places.segment == Segment::Groups && s.features.now.places.search.text.trim().is_empty() {
            let none = i18n::display("saved_group_favorites.sidebar_no_active");
            return ui::empty(k, &icons::USERS_ROUND, &none, "", None);
        }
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
    let available_h = crate::shell::window_height(s).max(320.0);
    let (mut height, mut person) = sizes(s.features.now.prefs.density, &items, available_h);
    // On phone/narrow widths, cap card height so thumbnails don't crowd out world titles.
    if width(s) < 520.0 && height > SIZES[1].0 {
        (height, person) = SIZES[1];
    }
    let now = &s.features.now;
    let version = (
        (items_ver, height.to_bits(), person.to_bits()),
        (now.info.revision, s.store.closed.revision, s.ui.images.revision()),
        (s.dark, s.zoom.to_bits(), now.prefs.reduce_effects),
        (
            now.decorations.templates.len(),
            now.decorations.local.len(),
            now.decorations.recent.len(),
            crate::shell::now_ms() / 60_000,
        ),
    );
    let (keys, drawn, kit) = (Rc::clone(&items), Rc::clone(&items), k.clone());
    ui::rows_versioned(
        "now-places-list",
        items.len(),
        height,
        version,
        move |_: &State, at| Cow::Owned(keys.get(at).map(Item::key).unwrap_or_default().to_owned()),
        move |s: &State, at| match drawn.get(at) {
            Some(item) => draw(s, &kit, item, height, person),
            None => el(),
        },
    )
}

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
            let cells = places.iter().map(|place| super::card::instance(s, k, place, height, *across)).collect();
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
    let single_card = cards && across == 1;
    row()
        .w_full()
        .gap(8.0)
        .pb(if cards { 8.0 } else { 0.0 })
        .items_stretch()
        // Wrapped, or a cell's own padding would push it out of line with the row above.
        .children(cells.into_iter().enumerate().map(|(at, cell)| {
            let wrap = col()
                .key(format!("cell-{at}"))
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .child(if cards { cell.w_full().grow(1.0) } else { cell.w_full() });
            if single_card { wrap.max_w(920.0) } else { wrap }
        }))
        .children((across - blank..across).map(|at| el().key(format!("cell-{at}")).grow(1.0).w(0.0)))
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
            ui::motion::chevron(!folded, 14.0, k.c.icon_faint)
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
