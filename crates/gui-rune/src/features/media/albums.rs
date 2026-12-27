//! Albums: one cover per world, or per person filed by how I know them.

use std::sync::Arc;

use rune::{El, GrowthSpec, ScrollSpec, SurfaceFit, col, row, text};
use rune_kit::Kit;
use vrcx_0_core::screenshots::ScreenshotFacet;

use super::model::WORLDS;
use super::{grid, load};
use crate::i18n::display;
use crate::state::State;
use crate::ui::{self, icons};

const MIN_WIDTH: f32 = 180.0;
const GAP: f32 = 12.0;
const CAPTION: f32 = 40.0;

#[derive(Clone)]
enum Line {
    Heading(String, usize),
    Covers(Vec<ScreenshotFacet>),
}

fn sections(s: &State) -> Vec<(Option<&'static str>, Vec<ScreenshotFacet>)> {
    let library = &s.features.media.library;
    if library.folder == WORLDS {
        return vec![(None, library.worlds.as_ref().clone())];
    }
    let me = s.store.me();
    let (mut friends, mut former, mut others) = (Vec::new(), Vec::new(), Vec::new());
    for facet in library.people.iter().filter(|facet| facet.id != me) {
        if s.store.roster.friends.contains_key(&facet.id) {
            friends.push(facet.clone());
        } else if library.former_friends.contains(&facet.id) {
            former.push(facet.clone());
        } else {
            others.push(facet.clone());
        }
    }
    [
        ("dialog.screenshot_metadata.people_section_friends", friends),
        ("dialog.screenshot_metadata.people_section_former_friends", former),
        ("dialog.screenshot_metadata.people_section_others", others),
    ]
    .into_iter()
    .filter(|(_, list)| !list.is_empty())
    .map(|(key, list)| (Some(key), list))
    .collect()
}

/// Shows everything with this person or world in it.
pub fn open(s: &mut State, world: bool, id: &str) {
    let search = &mut s.features.media.search;
    search.scope = super::model::Scope::default();
    if world {
        search.scope.worlds = vec![id.to_owned()];
    } else {
        search.scope.people = vec![id.to_owned()];
    }
    search.draft = Default::default();
    load::search(s);
}

fn cover(s: &State, k: &Kit, facet: &ScreenshotFacet, world: bool, width: f32) -> El {
    let height = (width * 9.0 / 16.0).floor();
    let name = if facet.name.is_empty() { facet.id.clone() } else { facet.name.clone() };
    let id = facet.id.clone();
    let look = s.features.media.pictures.thumb(&s.backend, &facet.cover_path, 0);
    col()
        .key(format!("album-{}", facet.id))
        .role("button")
        .label(name.clone())
        .focusable(true)
        .w(width)
        .on_press(move |s: &mut State| open(s, world, &id))
        .child(
            col()
                .size(width, height)
                .clip_rounded(8.0)
                .child(grid::picture(k, look, width, height, SurfaceFit::Fill)),
        )
        .child(
            col()
                .w_full()
                .h(CAPTION)
                .justify_center()
                .child(text(name).font(k.ty.small_medium).color(k.c.text_base).truncate())
                .child(
                    text(super::pictures::counted(
                        "dialog.screenshot_metadata.image_count",
                        facet.count.max(0) as usize,
                    ))
                    .font(k.ty.small)
                    .color(k.c.text_muted),
                ),
        )
}

pub fn view(s: &State, k: &Kit) -> El {
    let world = s.features.media.library.folder == WORLDS;
    let room = match s.features.media.grid.width {
        width if width > 0.0 => width,
        _ => 720.0,
    };
    let columns = (((room + GAP) / (MIN_WIDTH + GAP)).floor() as usize).max(1);
    let width = ((room - GAP * (columns - 1) as f32) / columns as f32).floor();
    let mut lines = Vec::new();
    for (title, list) in sections(s) {
        if let Some(title) = title {
            lines.push(Line::Heading(display(title), list.len()));
        }
        lines.extend(list.chunks(columns).map(|chunk| Line::Covers(chunk.to_vec())));
    }
    if lines.is_empty() {
        return ui::empty(
            k,
            &icons::IMAGES,
            &display("dialog.screenshot_metadata.empty_albums"),
            &display("dialog.screenshot_metadata.empty_albums_description"),
            None,
        );
    }
    let lines = Arc::new(lines);
    let keys = Arc::clone(&lines);
    let count = lines.len();
    col()
        .key(format!("media-albums-{world}"))
        .w_full()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("media-album-rows")
                .w_full()
                .px(crate::ui::edge())
                .on_layout(|s: &mut State, rect: [f32; 4]| {
                    let width = rect[2] - 40.0;
                    if width > 0.0 && (s.features.media.grid.width - width).abs() > 0.5 {
                        s.features.media.grid.width = width;
                        super::refresh(s);
                    }
                })
                .growth(GrowthSpec::default())
                .focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
                    count,
                    (width * 9.0 / 16.0).floor() + CAPTION + GAP,
                    move |_: &State, i| match keys.get(i) {
                        Some(Line::Covers(list)) => {
                            format!("albums-{}", list.first().map_or("", |f| f.id.as_str())).into()
                        }
                        _ => format!("album-row-{i}").into(),
                    },
                    move |s: &State, i| {
                        let k = ui::kit(s);
                        match lines.get(i) {
                            Some(Line::Heading(title, count)) => row()
                                .w_full()
                                .h(32.0)
                                .gap(8.0)
                                .items_center()
                                .child(
                                    text(title.clone()).font(k.ty.body_medium).color(k.c.text_base),
                                )
                                .child(
                                    text(crate::i18n::number(count)).font(k.ty.small).color(k.c.text_faint),
                                ),
                            Some(Line::Covers(list)) => row()
                                .w_full()
                                .gap(GAP)
                                .pb(GAP)
                                .children(list.iter().map(|f| cover(s, &k, f, world, width))),
                            None => rune::el(),
                        }
                    },
                ),
        )
}
