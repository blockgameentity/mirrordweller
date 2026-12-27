//! One picture: the stage, the strip of its neighbours and what is embedded in it.

use rune::{El, Key, KeyEvent, Tx, col, el, row, text};
use rune_kit::{Kit, Spinner};

use super::pictures::Look;
use super::state::{Mode, Shot};
use super::{actions, detail_load, details, grid, load, zoom};
use crate::i18n::display;
use crate::state::State;
use crate::ui::{self, icons};

const STRIP: usize = 12;
const NARROW_STAGE: f32 = 240.0;
/// Under this width a window that is taller than it is wide has the details below too.
const TALL: f32 = 1000.0;

pub fn open(s: &mut State, path: &str, tx: &mut Tx) {
    let media = &mut s.features.media;
    media.menu = None;
    s.ui.open = None;
    media.library.mode = Mode::Detail;
    media.library.selected.clear();
    media.library.anchor = None;
    if media.detail.path != path {
        media.zoom.reset();
    }
    detail_load::load(s, path);
    tx.focus("media-viewer", false);
}

/// Back to where the picture was opened from.
pub fn back(s: &mut State) {
    let media = &mut s.features.media;
    media.full = false;
    media.reveal = Some(media.detail.path.clone());
    media.library.mode =
        if media.search.scope.is_empty() { Mode::Browse } else { Mode::Results };
    if media.library.tree.is_none() {
        load::scan(s, false);
    }
}

/// Where the arrows lead: the list's neighbours, and past its ends the files
/// beside this one in the next folder over.
pub fn neighbors(s: &State) -> (Option<String>, Option<String>) {
    let media = &s.features.media;
    let shown = &media.grid.shown;
    let at = shown.iter().position(|shot| shot.path == media.detail.path);
    let meta = media.detail.meta.as_deref();
    let some = |path: &str| (!path.is_empty()).then(|| path.to_owned());
    let results = !media.search.scope.is_empty();
    if results {
        if let Some(at) = at {
            let len = shown.len();
            return (
                Some(shown[(at + len - 1) % len].path.clone()),
                Some(shown[(at + 1) % len].path.clone()),
            );
        }
    }
    // The file order runs oldest to newest; the grid usually the other way.
    let (mut before, mut after) = meta.map_or((None, None), |meta| {
        (some(&meta.previous.0), some(&meta.next.0))
    });
    if !media.library.oldest_first {
        std::mem::swap(&mut before, &mut after);
    }
    let cross = !super::model::is_virtual(&media.library.folder);
    let outside = |path: Option<String>| {
        path.filter(|path| {
            *path != media.detail.path && !shown.iter().any(|shot| shot.path == *path)
        })
    };
    let Some(at) = at else {
        return if cross { (before, after) } else { (None, None) };
    };
    let previous = match at.checked_sub(1) {
        Some(at) => Some(shown[at].path.clone()),
        None => outside(before).filter(|_| cross),
    };
    let next = match shown.get(at + 1) {
        Some(shot) => Some(shot.path.clone()),
        None => outside(after).filter(|_| cross),
    };
    (previous, next)
}

pub fn step(s: &mut State, forward: bool, tx: &mut Tx) {
    let (previous, next) = neighbors(s);
    if let Some(path) = if forward { next } else { previous } {
        open_keeping(s, &path, tx);
    }
}

/// Moves to another picture without closing the full-window view.
fn open_keeping(s: &mut State, path: &str, tx: &mut Tx) {
    let full = s.features.media.full;
    open(s, path, tx);
    s.features.media.full = full;
}

pub fn toggle_details(s: &mut State) {
    let hide = !s.features.media.detail.hide_details;
    s.features.media.detail.hide_details = hide;
    load::save_storage(s, load::DETAILS_KEY, (!hide).to_string());
}

pub fn current(s: &State) -> String {
    s.features.media.detail.path.clone()
}

pub fn toggle_favorite(s: &mut State) {
    let path = current(s);
    let favorite = s.features.media.library.favorites.paths.contains(&path);
    actions::set_favorite(s, &path, !favorite);
}

fn key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let path = current(s);
    let command = event.mods.cmd;
    match &event.key {
        Key::Left => step(s, false, tx),
        Key::Right => step(s, true, tx),
        Key::Delete => super::delete::confirm_delete(s, &path),
        Key::Escape if s.features.media.full => s.features.media.full = false,
        Key::Escape => back(s),
        Key::Text(text) => match text.to_lowercase().as_str() {
            "c" if command && event.mods.shift => super::print::copy(s, &path),
            "c" if command => actions::copy_image(s, &path),
            "i" if !command => toggle_details(s),
            "f" if !command => toggle_favorite(s),
            " " if !command => s.features.media.full = !s.features.media.full,
            _ => return false,
        },
        _ => return false,
    }
    true
}

fn stage(s: &State, k: &Kit) -> El {
    let media = &s.features.media;
    let path = current(s);
    let stamp = stamp_of(s, &path);
    let frame = col().w_full().grow(1.0).shrink().min_h(0.0).px(12.0);
    let state = |content: El| el().w_full().h_full().center().child(content);
    if let Some(error) = &media.detail.error {
        return frame.child(ui::empty(
            k,
            &icons::CIRCLE_ALERT,
            &display("message.image.load_failed"),
            error,
            None,
        ));
    }
    // The whole file, with the thumbnail standing in while it is read.
    match media.pictures.full(&s.backend, &path, stamp) {
        Look::Ready(image) => {
            frame.child(zoom::pane(k, &media.zoom, |s| &mut s.features.media.zoom, &image))
        }
        Look::Failed => frame.child(state(
            text(display("message.image.load_failed")).font(k.ty.ui).color(k.c.text_muted),
        )),
        Look::Loading => match media.pictures.thumb(&s.backend, &path, stamp) {
            Look::Ready(image) => {
                frame.child(el().w_full().h_full().pixels_fit(image.pixels(), rune::SurfaceFit::Fit))
            }
            _ => frame.child(state(Spinner::new().build(k))),
        },
    }
}

fn stamp_of(s: &State, path: &str) -> i64 {
    let media = &s.features.media;
    media.grid.shown.iter().find(|shot| shot.path == path).map_or(0, |shot| shot.modified_at)
}

/// The pictures around this one.
fn strip(s: &State, k: &Kit) -> Option<El> {
    let shown = &s.features.media.grid.shown;
    let path = current(s);
    let at = shown.iter().position(|shot| shot.path == path)?;
    if shown.len() < 2 {
        return None;
    }
    let width = s.features.media.zoom.pane_size[0];
    let room = if width > 0.0 { ((width / 90.0) as usize).clamp(3, STRIP * 2) } else { STRIP };
    let from = at.saturating_sub(room / 2).min(shown.len().saturating_sub(room));
    let to = (from + room).min(shown.len());
    Some(
        row()
            .key("viewer-strip")
            .label(display("dialog.screenshot_metadata.filmstrip"))
            .w_full()
            .h(64.0)
            .px(12.0)
            .gap(6.0)
            .items_center()
            .justify_center()
            .clip_soft(8.0)
            .children(shown[from..to].iter().map(|shot| frame(s, k, shot, shot.path == path))),
    )
}

fn frame(s: &State, k: &Kit, shot: &Shot, on: bool) -> El {
    let path = shot.path.clone();
    let look = s.features.media.pictures.thumb(&s.backend, &shot.path, shot.modified_at);
    let name = super::model::world_title(shot).unwrap_or(&shot.file_name).to_owned();
    let mut out = el()
        .key(format!("strip-{}", shot.path))
        .role("button")
        .label(name)
        .focusable(true)
        .size(84.0, 50.0)
        .radius(6.0)
        .border(2.0, if on { k.c.text_base } else { rune::Color::TRANSPARENT })
        .center()
        .on_press_tx(move |s: &mut State, tx| open_keeping(s, &path, tx))
        .child(el().size(80.0, 46.0).clip_rounded(4.0).child(grid::picture(
            k,
            look,
            80.0,
            46.0,
            rune::SurfaceFit::Fill,
        )));
    if !on {
        out = out.opacity(0.6);
    }
    out
}

/// Reads the two neighbours ahead, so the arrows do not wait.
fn read_ahead(s: &State) {
    let (previous, next) = neighbors(s);
    for path in [previous, next].into_iter().flatten() {
        let stamp = stamp_of(s, &path);
        let _ = s.features.media.pictures.full(&s.backend, &path, stamp);
    }
}

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let media = &s.features.media;
    read_ahead(s);
    let tall = crate::shell::is_portrait(s) && media.width < TALL;
    let narrow = media.width > 0.0 && (media.width < 700.0 || tall);
    let height = NARROW_STAGE.max(media.width * 0.6);
    let bar = super::toolbar::toolbar(s, k, layer);
    let mut picture = col()
        .h_full()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .min_h(0.0)
        .gap(8.0);
    let panel = (!media.detail.hide_details).then(|| details::view(s, k));
    let body = if narrow {
        // A small window scrolls: the picture keeps a useful height, and the
        // details follow it.
        let below = panel.map(|panel| panel.w_full());
        picture = picture
            .scroll(rune::ScrollSpec::default())
            .child(stage(s, k).grow(0.0).h(height).min_h(height))
            .children(strip(s, k))
            .children(below);
        row().w_full().grow(1.0).shrink().min_h(0.0).child(picture)
    } else {
        picture = picture.child(stage(s, k)).children(strip(s, k));
        row()
            .w_full()
            .grow(1.0)
            .shrink()
            .min_h(0.0)
            .child(picture)
            .children(panel.map(|panel| panel.w(300.0).h_full()))
    };
    col()
        .key("media-viewer")
        .w_full()
        .h_full()
        .min_h(0.0)
        .pb(8.0)
        .focusable(true)
        .on_key(key)
        .on_layout(|s: &mut State, rect: [f32; 4]| {
            if (s.features.media.width - rect[2]).abs() > 0.5 {
                s.features.media.width = rect[2];
            }
        })
        .on_drop_files(|s: &mut State, files, tx| {
            if let Some(path) = files.first() {
                open(s, &path.to_string_lossy(), tx);
            }
        })
        .child(bar)
        .child(body)
}

pub fn fullscreen(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let media = &s.features.media;
    if !media.full || s.route != crate::state::Route::ScreenshotMetadata {
        return;
    }
    if media.library.mode != Mode::Detail {
        return;
    }
    let path = current(s);
    let stamp = stamp_of(s, &path);
    let Look::Ready(image) = media.pictures.full(&s.backend, &path, stamp) else { return };
    zoom::full_screen(
        k,
        layer,
        &media.zoom,
        |s| &mut s.features.media.zoom,
        &image,
        |s| s.features.media.full = false,
        key,
    );
}
