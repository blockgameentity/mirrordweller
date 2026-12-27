//! The virtual grid of pictures: only the rows on screen are built, and only
//! their thumbnails are read.

use rune::{Color, El, GrowthSpec, ScrollSpec, SurfaceFit, Tx, col, el, icon, row, text};
use rune_kit::{Checkbox, IconButton, IconButtonVariant, Kit};

use super::model;
use super::pictures::Look;
use super::state::{Mode, Row, Shot, HEADER_HEIGHT};
use crate::state::State;
use crate::ui::{self, icons};

pub const LIST: &str = "media-grid";

/// The picture itself, or why it is not there yet.
pub fn picture(k: &Kit, look: Look, width: f32, height: f32, fit: SurfaceFit) -> El {
    let frame = el().size(width, height).center();
    match look {
        Look::Ready(image) => frame.pixels_fit(image.pixels(), fit),
        Look::Loading => frame.fill(k.c.surface_raised),
        Look::Failed => {
            frame.fill(k.c.surface_raised).child(icon(&icons::IMAGE, 20.0).color(k.c.icon_faint))
        }
    }
}

/// Opens the picture, or selects it while others are selected.
pub fn press(s: &mut State, path: &str, tx: &mut Tx) {
    let shift = tx.mods().shift;
    if s.features.media.library.selected.is_empty() && !tx.mods().cmd {
        super::viewer::open(s, path, tx);
    } else {
        toggle(s, path, shift);
    }
}

pub fn toggle(s: &mut State, path: &str, shift: bool) {
    let shown = s.features.media.grid.shown.clone();
    let keys: Vec<&str> = shown.iter().map(|shot| shot.path.as_str()).collect();
    let library = &mut s.features.media.library;
    model::select(&mut library.selected, &mut library.anchor, &keys, path, shift);
}

fn tile(s: &State, k: &Kit, shot: &Shot, width: f32, height: f32, words: f32) -> El {
    let media = &s.features.media;
    let path = shot.path.clone();
    let selected = media.library.selected.contains(&shot.path);
    let selecting = !media.library.selected.is_empty();
    let favorite = media.library.favorites.paths.contains(&shot.path);
    let hovered = s.ui.is_open(&format!("shot-hover-{}", shot.path));
    let image = media.pictures.thumb(&s.backend, &shot.path, shot.modified_at);
    let photo = height - words;
    let time = model::date_time(model::captured_ms(shot));
    let title = model::world_title(shot).map(str::to_owned);
    let (press_path, menu_path, hover_path) = (path.clone(), path.clone(), path.clone());

    let mut top = el().size(width, photo).clip_rounded(8.0).child(picture(
        k,
        image,
        width,
        photo,
        SurfaceFit::Fill,
    ));
    if selecting || hovered {
        let mark = path.clone();
        top = top.child(
            el().pin(Some(6.0), Some(6.0), None, None).radius(4.0).fill(k.c.page).child(
                Checkbox::new(selected)
                    .label(format!(
                        "{} {}",
                        crate::i18n::display("common.actions.select"),
                        shot.file_name
                    ))
                    .hide_label()
                    .on_toggle_tx(move |s: &mut State, tx: &mut Tx| {
                        let shift = tx.mods().shift;
                        toggle(s, &mark, shift);
                    })
                    .build(k)
                    .key(format!("shot-check-{path}")),
            ),
        );
    }
    if !selecting && (hovered || favorite) {
        let star = path.clone();
        let label = crate::i18n::display(if favorite {
            "dialog.screenshot_metadata.unfavorite"
        } else {
            "dialog.screenshot_metadata.favorite"
        });
        top = top.child(
            el().pin(None, Some(6.0), Some(6.0), None).radius(6.0).fill(k.c.page).child(
                (if favorite { ui::tinted(&icons::STAR_FILLED, ui::gold(k)) } else { IconButton::new(&icons::STAR) })
                    .label(label.clone())
                    .help(label)
                    .variant(IconButtonVariant::Ghost)
                    .on_press(move |s: &mut State| super::actions::set_favorite(s, &star, !favorite))
                    .build(k)
                    .key(format!("shot-star-{path}")),
            ),
        );
    }

    let mut caption = col().w(width).h(words).px(2.0).justify_center();
    if words >= 36.0 {
        match title {
            Some(title) => {
                caption = caption
                    .child(text(title).font(k.ty.small_medium).color(k.c.text_base).truncate())
                    .child(text(time).font(k.ty.small).color(k.c.text_muted).truncate());
            }
            None => caption = caption.child(text(time).font(k.ty.small).color(k.c.text_base).truncate()),
        }
    } else {
        caption = caption.child(text(time).font(k.ty.small).color(k.c.text_muted).truncate());
    }

    col()
        .key(format!("shot-{}", shot.path))
        .role("button")
        .label(shot.file_name.clone())
        .focusable(true)
        .w(width)
        .h(height)
        .radius(8.0)
        .border(2.0, if selected { k.c.border_strong } else { Color::TRANSPARENT })
        .on_press_tx(move |s: &mut State, tx| press(s, &press_path, tx))
        .on_secondary_press(move |s: &mut State, at, _| {
            s.features.media.menu = Some(super::menu::Open { path: menu_path.clone(), at });
        })
        .on_hover_change(move |s: &mut State, inside, _| {
            let key = format!("shot-hover-{hover_path}");
            if inside && s.ui.open.as_deref().is_none_or(|open| open.starts_with("shot-hover-")) {
                s.ui.open = Some(key);
            } else if !inside && s.ui.is_open(&key) {
                s.ui.open = None;
            }
        })
        .child(top)
        .child(caption)
}

fn draw_row(s: &State, k: &Kit, index: usize) -> El {
    let media = &s.features.media;
    let grid = &media.grid;
    let (_, gap, words) = if media.library.mode == Mode::Results {
        super::state::Density::Standard.tile()
    } else {
        media.library.density.tile()
    };
    match grid.rows.get(index) {
        Some(Row::Month { label, count, .. }) => row()
            .w_full()
            .h(HEADER_HEIGHT)
            .items_center()
            .gap(8.0)
            .child(text(label.clone()).font(k.ty.body_medium).color(k.c.text_base))
            .child(text(crate::i18n::number(count)).font(k.ty.small).color(k.c.text_faint)),
        Some(Row::Tiles { from, to }) => row().w_full().h(grid.tile.1 + gap).gap(gap).children(
            grid.shown[*from..*to]
                .iter()
                .map(|shot| tile(s, k, shot, grid.tile.0, grid.tile.1, words)),
        ),
        None => el(),
    }
}

/// The list of rows. Measures its own width to choose how many columns fit.
pub fn view(s: &State) -> El {
    let grid = &s.features.media.grid;
    let count = grid.rows.len();
    let height = grid.tile.1.max(HEADER_HEIGHT);
    col()
        .key(LIST)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("media-grid-rows")
                .w_full()
                .px(crate::ui::edge())
                .on_layout(|s: &mut State, rect: [f32; 4]| {
                    let width = rect[2] - crate::ui::edge() * 2.0;
                    if width > 0.0 && (s.features.media.grid.width - width).abs() > 0.5 {
                        s.features.media.grid.width = width;
                        super::refresh(s);
                    }
                })
                .growth(GrowthSpec::default())
                .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
                    count,
                    height,
                    |s: &State, i| {
                        let grid = &s.features.media.grid;
                        match grid.rows.get(i) {
                            Some(Row::Month { key, .. }) => format!("month-{key}").into(),
                            Some(Row::Tiles { from, .. }) => {
                                format!("tiles-{}", grid.shown[*from].path).into()
                            }
                            None => format!("row-{i}").into(),
                        }
                    },
                    |s: &State, i| draw_row(s, &ui::kit(s), i),
                )
                .virtual_rows_version((grid.version, crate::i18n::moment::style()))
                .on_visible_rows(|s: &mut State, range| {
                    let moved = s.features.media.grid.first != range.start;
                    if moved {
                        super::browse::scrolled(s, range.start);
                    }
                    moved
                }),
        )
}
