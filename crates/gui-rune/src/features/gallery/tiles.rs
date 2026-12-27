//! The virtual grid both pages draw: only the rows on screen are built, and
//! only their pictures are asked for.

use std::rc::Rc;

use rune::{Color, El, GrowthSpec, PointerPress, ScrollSpec, SurfaceFit, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, IconButton, IconButtonVariant, Kit};

use super::state::{Item, Place, PrintFilter};
use super::{actions, stock, viewer};
use crate::gallery::Tab;
use crate::i18n;
use crate::inventory::{Density, Source, density_config};
use crate::state::State;
use crate::ui::{self, icons};

/// The items the grid shows, by index into the shelf.
pub fn visible(s: &State, place: Place) -> Vec<usize> {
    let gallery = &s.features.gallery;
    let Some(shelf) = gallery.shelf(place) else { return Vec::new() };
    let filter = gallery.print_filter;
    (0..shelf.items.len())
        .filter(|&at| {
            if place != actions::PRINTS || filter == PrintFilter::All {
                return true;
            }
            let favorite = gallery.favorites.ids.contains(&shelf.items[at].id);
            favorite == (filter == PrintFilter::Favorites)
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
struct Shape {
    columns: usize,
    width: f32,
    photo: f32,
    words: f32,
    gap: f32,
}

fn density(s: &State, place: Place) -> Density {
    match place {
        Place::Files(_) => s.features.gallery.density,
        Place::Stock(..) => s.features.gallery.stock_density,
    }
}

fn shape(s: &State, place: Place) -> Shape {
    let config = density_config(density(s, place));
    let (min, ratio, words) = match place {
        Place::Files(Tab::Gallery) => (config.file_tile_min_width, 3.0 / 4.0, 0.0),
        Place::Files(Tab::Icons) => (config.file_tile_min_width, 1.0, 0.0),
        Place::Files(Tab::Prints) => (config.prints_tile_min_width.min(250.0), 1440.0 / 2048.0, 40.0),
        Place::Stock(..) => {
            let file = place.stock_tab().is_some_and(|tab| tab.source == Source::File);
            (config.file_tile_min_width.min(200.0), 1.0, if file { 40.0 } else { 74.0 })
        }
    };
    // Two beside each other on a phone.
    let min = if ui::phone() { min.min(150.0) } else { min };
    // Emojis have no names: no room is kept for words none of them has.
    let bare = words == 40.0
        && s.features.gallery.shelf(place).is_some_and(|shelf| {
            shelf.items.iter().all(|it| it.title.is_empty() && it.note.is_empty())
        });
    // Their style goes on the picture then, see `marks`.
    let words = if bare { 0.0 } else { words };
    let width = s.features.gallery.width;
    let width = if width > 0.0 { width - ui::edge() * 2.0 } else { 960.0 };
    let gap = config.tile_grid_gap;
    let columns = ((width + gap) / (min + gap)).floor().max(1.0) as usize;
    let tile = ((width - gap * (columns as f32 - 1.0)) / columns as f32).floor();
    Shape { columns, width: tile, photo: (tile * ratio).round(), words, gap }
}

fn picture(s: &State, k: &Kit, item: &Item, width: f32, height: f32, fit: SurfaceFit) -> El {
    let frame = el().size(width, height).center().fill(k.c.surface_raised);
    let sheet = super::sprite::Sheet::of(&item.raw);
    let pixels = match item.stand_in.as_ref().filter(|image| image.is_ready()) {
        Some(image) => Some(image.pixels().clone()),
        // A sheet is asked for whole: each frame is only a part of it.
        None if sheet.is_some() => s.ui.images.get(&s.backend, &item.preview, 512.0),
        None => s.ui.images.get(&s.backend, &item.image, width),
    };
    match (pixels, sheet) {
        (Some(pixels), Some(sheet)) => frame.child(super::sprite::view(&pixels, sheet, width.min(height))),
        (Some(pixels), None) => frame.pixels_fit(&pixels, fit),
        (None, _) => frame.child(icon(&icons::IMAGE, 20.0).color(k.c.icon_faint)),
    }
}

fn toggle(s: &mut State, place: Place, id: &str, shift: bool) {
    let shown = visible(s, place);
    let Some(shelf) = s.features.gallery.shelf(place) else { return };
    let items = shelf.items.clone();
    let keys: Vec<&str> = shown.iter().map(|&at| items[at].id.as_str()).collect();
    let gallery = &mut s.features.gallery;
    let anchor = gallery.anchor.as_deref().and_then(|a| keys.iter().position(|key| *key == a));
    let at = keys.iter().position(|key| *key == id);
    match (shift, anchor, at) {
        (true, Some(anchor), Some(at)) => {
            for key in &keys[anchor.min(at)..=anchor.max(at)] {
                gallery.selected.insert((*key).to_owned());
            }
        }
        _ => {
            if !gallery.selected.remove(id) {
                gallery.selected.insert(id.to_owned());
            }
            gallery.anchor = Some(id.to_owned());
        }
    }
}

/// What a click does: select while selecting, else use or show.
fn press(s: &mut State, place: Place, id: &str, tx: &mut Tx) {
    let Some(item) = s.features.gallery.item(place, id).cloned() else { return };
    match place {
        Place::Files(tab) => {
            if !s.features.gallery.selected.is_empty() || tx.mods().cmd || tx.mods().shift {
                toggle(s, place, id, tx.mods().shift);
            } else if tab != Tab::Prints
                && !actions::is_locked(s, tab, id)
                && !actions::is_current(s, tab, id)
            {
                actions::use_picture(s, tab, id);
            } else {
                viewer::open(s, place, &item);
            }
        }
        Place::Stock(..) => viewer::open(s, place, &item),
    }
}

fn badge(k: &Kit, label: String) -> El {
    el().radius(6.0)
        .fill(k.c.page)
        .px(6.0)
        .py(2.0)
        .child(text(label).font(k.ty.small_medium).color(k.c.text_base))
}

fn marks(s: &State, k: &Kit, place: Place, item: &Item) -> Vec<El> {
    let gallery = &s.features.gallery;
    let mut out = Vec::new();
    match place {
        Place::Files(tab) => {
            if actions::is_current(s, tab, &item.id) {
                out.push(badge(k, i18n::display("dialog.gallery_icons.current")));
            }
            if tab == Tab::Prints && gallery.favorites.ids.contains(&item.id) {
                out.push(badge(k, i18n::display("view.tools.prints_favorites.favorite_badge")));
            }
            if tab != Tab::Prints && actions::is_locked(s, tab, &item.id) {
                out.push(badge(k, "VRC+".to_owned()));
            }
        }
        Place::Stock(..) => {
            if stock::is_equipped(&item.raw) {
                out.push(badge(k, i18n::display("dialog.inventory.equipped")));
            }
            if item.title.is_empty() && !item.badges.is_empty() {
                out.push(badge(k, item.badges.join(" \u{b7} ")));
            }
        }
    }
    out
}

/// The button under an inventory item.
fn primary(s: &State, k: &Kit, place: Place, item: &Item) -> Option<El> {
    if place.stock_tab()?.source != Source::Inventory {
        return None;
    }
    let (label, id) = (item.id.clone(), item.id.clone());
    let button = if stock::is_bundle(&item.raw) && !stock::is_archived(&item.raw) {
        Button::new(i18n::display("dialog.gallery_icons.consume_bundle"))
            .on_press(move |s: &mut State| stock::consume(s, place, id.clone()))
    } else {
        stock::slot(&item.raw, s.store.me())?;
        let key = if stock::is_equipped(&item.raw) {
            "dialog.inventory.unequip"
        } else {
            "dialog.inventory.equip"
        };
        Button::new(i18n::display(key)).on_press(move |s: &mut State| {
            if let Some(item) = s.features.gallery.item(place, &id).cloned() {
                stock::toggle_equip(s, place, &item);
            }
        })
    };
    Some(
        button
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .disabled(s.features.gallery.busy)
            .build(k)
            .key(format!("act-{label}")),
    )
}

fn has_menu(place: Place) -> bool {
    match place {
        Place::Files(_) => true,
        Place::Stock(..) => place.stock_tab().is_some(),
    }
}

fn tile(s: &State, k: &Kit, place: Place, item: &Item, shape: Shape) -> El {
    let gallery = &s.features.gallery;
    let selectable = matches!(place, Place::Files(_));
    let selected = gallery.selected.contains(&item.id);
    let selecting = selectable && !gallery.selected.is_empty();
    let hover = format!("gal-hover-{}", item.id);
    let hovered = s.ui.is_open(&hover);
    let fit = match place {
        Place::Files(Tab::Gallery | Tab::Icons) => SurfaceFit::Fill,
        _ => SurfaceFit::Fit,
    };
    let mut top = el()
        .size(shape.width, shape.photo)
        .clip_rounded(8.0)
        .child(picture(s, k, item, shape.width, shape.photo, fit));
    let badges = marks(s, k, place, item);
    if !badges.is_empty() {
        top = top.child(row().pin(Some(6.0), None, None, Some(6.0)).gap(4.0).children(badges));
    }
    if selectable && (selecting || hovered) {
        let id = item.id.clone();
        top = top.child(
            el().pin(Some(6.0), Some(6.0), None, None).radius(4.0).fill(k.c.page).child(
                Checkbox::new(selected)
                    .label(format!("{} {}", i18n::display("common.actions.select"), super::viewer::called(place, item)))
                    .hide_label()
                    .on_toggle_tx(move |s: &mut State, tx: &mut Tx| {
                        let shift = tx.mods().shift;
                        toggle(s, place, &id, shift);
                    })
                    .build(k)
                    .key(format!("check-{}", item.id)),
            ),
        );
    }
    if hovered && !selecting && has_menu(place) {
        let id = item.id.clone();
        let label = i18n::t("common.actions.more_actions", "More actions");
        top = top.child(
            el().pin(None, Some(6.0), Some(6.0), None).radius(6.0).fill(k.c.page).child(
                IconButton::new(&icons::ELLIPSIS).label(label)
                    .variant(IconButtonVariant::Ghost)
                    .on_press(move |s: &mut State| {
                        super::menu::open(s, &id, None);
                    })
                    .build(k)
                    .key(format!("more-{}", item.id)),
            ),
        );
    }

    let mut out = col()
        .key(format!("tile-{}", item.id))
        .role("button")
        .label(super::viewer::called(place, item))
        .focusable(true)
        .w(shape.width)
        .radius(8.0)
        .border(2.0, if selected { k.c.border_strong } else { Color::TRANSPARENT })
        .child(top);
    if shape.words > 0.0 {
        let second = match place {
            Place::Files(_) => item.note.clone(),
            Place::Stock(..) if item.title.is_empty() => String::new(),
            Place::Stock(..) => item.badges.join(" \u{b7} "),
        };
        let mut words = col()
            .w(shape.width)
            .h(shape.words)
            .px(2.0)
            .pt(4.0);
        // An unnamed item has no title line: what follows moves up.
        if !item.title.is_empty() {
            words = words.child(text(item.title.clone()).font(k.ty.small_medium).color(k.c.text_base).truncate());
        }
        words = words.child(text(second).font(k.ty.small).color(k.c.text_muted).truncate());
        if let Some(button) = primary(s, k, place, item) {
            words = words.child(row().pt(4.0).child(button));
        }
        out = out.child(words);
    }
    let (press_id, menu_id) = (item.id.clone(), item.id.clone());
    out.on_press_tx(move |s: &mut State, tx| press(s, place, &press_id, tx))
        .on_secondary_press(move |s: &mut State, at: PointerPress, _| {
            super::menu::open(s, &menu_id, Some(at));
        })
        .on_hover_change(move |s: &mut State, inside, _| {
            if inside && s.ui.open.as_deref().is_none_or(|open| open.starts_with("gal-hover-")) {
                s.ui.open = Some(hover.clone());
            } else if !inside && s.ui.is_open(&hover) {
                s.ui.open = None;
            }
        })
}

/// The grid of `place`. Measures its width to choose how many columns fit.
pub fn view(s: &State, place: Place) -> El {
    let shown = Rc::new(visible(s, place));
    let shape = shape(s, place);
    let count = shown.len().div_ceil(shape.columns);
    let height = shape.photo + shape.words + shape.gap + 4.0;
    let version = s.features.gallery.shelf(place).map_or(0, |shelf| shelf.version);
    let version = version << 8 | shape.columns as u64;
    let (keys, rows) = (Rc::clone(&shown), shown);
    let key = place.key();
    col()
        .key(format!("gallery-grid-{key}"))
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("gallery-grid-rows")
                .w_full()
                .px(ui::edge())
                .growth(GrowthSpec::default())
                .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
                    count,
                    height,
                    move |_: &State, row| {
                        format!("row-{}", keys.get(row * shape.columns).copied().unwrap_or(row)).into()
                    },
                    move |s: &State, index| {
                        let k = ui::kit(s);
                        let Some(shelf) = s.features.gallery.shelf(place) else { return el() };
                        let from = index * shape.columns;
                        let to = (from + shape.columns).min(rows.len());
                        row().w_full().h(height).gap(shape.gap).items_start().children(
                            rows.get(from..to)
                                .unwrap_or_default()
                                .iter()
                                .filter_map(|&at| shelf.items.get(at))
                                .map(|item| tile(s, &k, place, item, shape)),
                        )
                    },
                )
                .virtual_rows_version((version, crate::i18n::moment::style())),
        )
}

