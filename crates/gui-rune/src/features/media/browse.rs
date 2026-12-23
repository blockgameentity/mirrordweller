//! The page: search bar, folders on the left, pictures in the middle.

use rune::{El, Key, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Kit};

use super::model::{self, FAVORITES, PEOPLE, TIMELINE, WORLDS};
use super::state::{Mode, Row};
use super::{albums, grid, load, results, search, viewer};
use crate::i18n::display;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

const NARROW: f32 = 640.0;


pub fn actions(s: &State, k: &Kit, _layer: &mut Vec<El>) -> Vec<El> {
    let scanning = s.features.media.library.scanning;
    vec![
        Button::new(display("assistant.title"))
            .icon(&icons::SPARKLES)
            .variant(ButtonVariant::Ghost)
            .on_press_tx(ask)
            .build(k)
            .key("media-ask"),
        Button::new(display("common.actions.refresh"))
            .icon(&icons::REFRESH_CW)
            .variant(ButtonVariant::Ghost)
            .disabled(scanning)
            .on_press(|s: &mut State| load::scan(s, true))
            .build(k)
            .key("media-refresh"),
    ]
}

/// Asks the assistant about the pictures, or about the one person or world searched.
fn ask(s: &mut State, tx: &mut Tx) {
    use crate::entitydialog::Kind;
    let media = &s.features.media;
    let scope = &media.search.scope;
    let one = |ids: &[String], facets: &[vrcx_0_core::screenshots::ScreenshotFacet]| {
        let id = ids.first()?;
        let facet = facets.iter().find(|facet| facet.id == *id)?;
        Some((facet.id.clone(), facet.name.clone()))
    };
    let about = match (scope.people.len(), scope.worlds.len()) {
        (1, 0) => one(&scope.people, &media.library.people).map(|each| (Kind::User, each)),
        (0, 1) => one(&scope.worlds, &media.library.worlds).map(|each| (Kind::World, each)),
        _ => None,
    };
    crate::features::assistant::ask_about_screenshots(
        s,
        about.as_ref().map(|(kind, (id, name))| (*kind, id.as_str(), name.as_str())),
        tx,
    );
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let media = &s.features.media;
    if media.library.mode == Mode::Detail {
        return viewer::view(s, k, layer);
    }
    let narrow = media.width > 0.0 && media.width < NARROW;
    let bar = search::bar(s, k, layer);
    let results_mode = media.library.mode == Mode::Results;
    let mut body = row().w_full().h_full().min_h(0.0);
    if !results_mode && !narrow {
        body = body.child(super::rail::rail(s, k));
    }
    let main = if results_mode {
        results::view(s, k, layer)
    } else {
        folder_view(s, k, layer, narrow)
    };
    body = body.child(main);
    let content = body
        .key("media-body")
        .on_layout(|s: &mut State, rect: [f32; 4]| {
            if (s.features.media.width - rect[2]).abs() > 0.5 {
                s.features.media.width = rect[2];
            }
        })
        .on_drop_files(|s: &mut State, files, tx| {
            if let Some(path) = files.first() {
                viewer::open(s, &path.to_string_lossy(), tx);
            }
        })
        .on_key(|s: &mut State, event, _tx| {
            let library = &mut s.features.media.library;
            if event.key != Key::Escape || library.selected.is_empty() {
                return false;
            }
            library.selected.clear();
            library.anchor = None;
            true
        });
    ui::page("screenshots", Some(bar), content)
}

/// A scan or load failure, or the spinner, in place of the whole list.
fn blocked(s: &State, k: &Kit) -> Option<El> {
    let library = &s.features.media.library;
    if let Load::Failed(_) = library.tree_load {
        return ui::loading(k, &library.tree_load, |s: &mut State, _| load::scan(s, false));
    }
    if library.folder == FAVORITES || !library.images.is_empty() {
        return None;
    }
    if library.tree.is_none() {
        return ui::loading(k, &Load::Loading, |_, _| {});
    }
    ui::loading(k, &library.images_load, |s: &mut State, _| load::load_images(s))
}

fn folder_view(s: &State, k: &Kit, layer: &mut Vec<El>, narrow: bool) -> El {
    let media = &s.features.media;
    let folder = media.library.folder.as_str();
    let header = super::rail::header(s, k, layer, narrow);
    let album = folder == WORLDS || folder == PEOPLE;
    let content = if album {
        albums::view(s, k)
    } else if let Some(state) = blocked(s, k) {
        state
    } else if media.grid.shown.is_empty() {
        empty(k, folder == FAVORITES)
    } else {
        pictures(s, k, folder == TIMELINE)
    };
    let mut main = col()
        .h_full()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .min_h(0.0)
        .child(header);
    if let Some(error) = &media.library.scan_error {
        main = main.child(
            text(error.clone()).font(k.ty.small).color(k.c.danger.fg).px(20.0).pb(6.0).wrap(),
        );
    }
    main.child(content.w_full().grow(1.0).shrink().min_h(0.0))
        .children(super::bars::progress(s, k))
        .children(super::bars::selection_bar(s, k, layer))
}

fn empty(k: &Kit, favorites: bool) -> El {
    let (title, detail) = if favorites {
        (
            "dialog.screenshot_metadata.empty_favorites",
            "dialog.screenshot_metadata.empty_favorites_description",
        )
    } else {
        (
            "dialog.screenshot_metadata.empty_gallery",
            "dialog.screenshot_metadata.empty_gallery_description",
        )
    };
    let picture = if favorites { &icons::STAR } else { &icons::IMAGES };
    ui::empty(k, picture, &display(title), &display(detail), None)
}

/// The grid, with the month scrubber beside the timeline.
pub fn pictures(s: &State, k: &Kit, timeline: bool) -> El {
    let restore = format!("media-restore-{}", s.features.media.library.folder);
    let list = grid::view(s).child(el().key(restore).size(0.0, 0.0).on_mount(restore_scroll));
    if !timeline {
        return list;
    }
    let grid = &s.features.media.grid;
    let mut marks: Vec<(String, usize)> = Vec::new();
    for (at, each) in grid.rows.iter().enumerate() {
        if let Row::Month { key, .. } = each {
            let month = key.get(..7).unwrap_or(key);
            if marks.last().is_none_or(|(last, _)| last != month) {
                marks.push((month.to_owned(), at));
            }
        }
    }
    let current = grid.month().map(|(key, _)| key.get(..7).unwrap_or(key).to_owned());
    let mut out = row().w_full().min_h(0.0);
    out = out.child(list.h_full());
    if marks.len() >= 2 {
        let mut side = col()
            .key("media-months")
            .w(76.0)
            .h_full()
            .gap(2.0)
            .pr(8.0)
            .scroll(rune::ScrollSpec::default());
        for (month, at) in marks {
            let on = current.as_deref() == Some(month.as_str());
            let label = model::month_label(&month);
            side = side.child(
                row()
                    .key(format!("month-{month}"))
                    .role("button")
                    .label(label.clone())
                    .focusable(true)
                    .w_full()
                    .h(22.0)
                    .px(6.0)
                    .radius(6.0)
                    .items_center()
                    .hover_fill(k.c.hover)
                    .on_press_tx(move |s: &mut State, tx| jump(s, at, tx))
                    .child(text(label).font(k.ty.small).color(if on {
                        k.c.text_base
                    } else {
                        k.c.text_faint
                    })),
            );
        }
        out = out.child(side);
    }
    out
}

fn row_top(s: &State, row: usize) -> f32 {
    let (_, gap, _) = s.features.media.library.density.tile();
    s.features.media.grid.top_of(row, gap)
}

fn jump(s: &mut State, row: usize, tx: &mut Tx) {
    tx.scroll_to_y(grid::LIST, row_top(s, row));
}

/// Where the user was: the picture just looked at, else the folder's last spot.
fn restore_scroll(s: &mut State, tx: &mut Tx) {
    let media = &mut s.features.media;
    let at = match media.reveal.take().and_then(|path| media.grid.row_of(&path)) {
        Some(row) => row_top(s, row.saturating_sub(1)),
        None => {
            let folder = &s.features.media.library.folder;
            s.features.media.library.scroll.get(folder).copied().unwrap_or(0.0)
        }
    };
    if at > 0.0 {
        tx.scroll_to_instant(grid::LIST, 0.0, at);
    }
}

/// The first row on screen changed.
pub fn scrolled(s: &mut State, first: usize) {
    s.features.media.grid.first = first;
    if s.features.media.library.mode != Mode::Browse {
        return;
    }
    let top = row_top(s, first);
    let library = &mut s.features.media.library;
    let folder = library.folder.clone();
    library.scroll.insert(folder, top);
    load::save_scroll(s);
}

pub fn choose(s: &mut State, folder: &str) {
    s.ui.open = None;
    let library = &mut s.features.media.library;
    if library.folder == folder {
        return;
    }
    library.folder = folder.to_owned();
    library.wanted = folder.to_owned();
    library.selected.clear();
    library.anchor = None;
    s.features.media.grid.first = 0;
    load::save_config(s, load::FOLDER_KEY, folder.to_owned());
    load::load_images(s);
}

