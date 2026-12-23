//! Screenshots taken in this world.

use std::sync::Arc;

use rune::{El, ImageCache, SurfaceFit, col, el, row};
use rune_kit::{Dialog, Kit, Spinner};
use vrcx_0_core::screenshots::ScreenshotLibraryImage;

use super::widgets::{note, small};
use crate::i18n;
use crate::features::media::{Open, open_screenshots};
use crate::state::State;
use crate::store::Load;

/// The panel decodes at most this many.
const SHOWN: usize = 60;

#[derive(Clone)]
pub struct Shot {
    path: String,
    name: String,
    image: Option<Arc<rune::Image>>,
}

#[derive(Clone, Default)]
pub struct Shots {
    /// Whether this computer keeps a screenshot library.
    pub supported: bool,
    load: Load,
    found: Vec<Shot>,
    total: usize,
    scanning: bool,
    preview: Option<usize>,
}

impl std::fmt::Debug for Shots {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shots").field("total", &self.total).finish()
    }
}

/// Three flat-coloured pictures, for the demo scenes.
pub fn demo() -> Shots {
    let cache = rune::ImageCache::new(Arc::new(|| {}));
    let shot = |at: usize, color: [u8; 4]| {
        let image = cache.rgba(160, 90, color.repeat(160 * 90));
        let _ = image.wait();
        Shot {
            path: format!("/pictures/VRChat/VRChat_2026-12-2{at}_21-00-00.png"),
            name: format!("VRChat_2026-12-2{at}_21-00-00.png"),
            image: Some(Arc::new(image)),
        }
    };
    Shots {
        supported: true,
        load: Load::Ready,
        found: vec![shot(0, [90, 120, 190, 255]), shot(1, [170, 110, 90, 255]), shot(2, [80, 150, 110, 255])],
        total: 3,
        ..Shots::default()
    }
}

pub fn supported(s: &mut State) {

    let generation = s.features.worldview.generation;
    s.backend.blocking(
        "app__host_capabilities",
        |_| {
            let found = vrcx_0_host_desktop::host_capabilities::current_host_capabilities();
            Ok::<_, String>(found.screenshot_cache.supported)
        },
        move |s, result, _| {
            if s.features.worldview.is(generation) {
                s.features.worldview.shots.supported = result.unwrap_or(false);
            }
        },
    );
}

pub fn ensure(s: &mut State) {
    if s.features.worldview.shots.load == Load::Idle {
        reload(s, false);
    }
}

/// Scans for new pictures (all of them again when `force`) and lists this
/// world's.
fn reload(s: &mut State, force: bool) {
    let wv = &mut s.features.worldview;
    wv.shots.load = Load::Loading;
    let (id, generation) = (wv.id.clone(), wv.generation);
    s.backend.blocking(
        "app__screenshot_library_world",
        move |host| {
            host.start_screenshot_library_scan(force);
            let images: Vec<ScreenshotLibraryImage> =
                host.screenshots().world_screenshots(&id).map_err(|error| error.to_string())?;
            let scanning = host.screenshots().scan_status().running;
            let total = images.len();
            let app = host.app().clone();
            let cache = ImageCache::new(Arc::new(move || app.update(|_s, _tx| {})));
            let found: Vec<Shot> = images
                .into_iter()
                .take(SHOWN)
                .map(|image| Shot {
                    image: std::fs::read(&image.path).ok().map(|b| Arc::new(cache.load_scaled(b, 420.0, 2.0))),
                    path: image.path,
                    name: image.file_name,
                })
                .collect();
            Ok::<_, String>((found, total, scanning))
        },
        move |s, result, _| {
            if !s.features.worldview.is(generation) {
                return;
            }
            let shots = &mut s.features.worldview.shots;
            match result {
                Ok((found, total, scanning)) => {
                    shots.found = found;
                    shots.total = total;
                    shots.scanning = scanning;
                    shots.load = Load::Ready;
                }
                Err(error) => shots.load = Load::Failed(error),
            }
        },
    );
}

fn picture(k: &Kit, shot: &Shot, width: f32, height: f32, fit: SurfaceFit) -> El {
    let frame = el().size(width, height).clip_rounded(6.0).fill(k.c.surface_raised);
    match shot.image.as_ref().filter(|image| image.is_ready() && image.error().is_none()) {
        Some(image) => frame.child(el().size(width, height).pixels_fit(image.pixels(), fit)),
        None => frame,
    }
}

pub fn view(s: &State, k: &Kit) -> El {
    let shots = &s.features.worldview.shots;
    let count = i18n::display_with("dialog.screenshot_metadata.image_count", &[("count", &shots.total.to_string())]);
    let mut body = col()
        .key("world-shots")
        .w_full()
        .gap(6.0)
        .child(note(k, &count))
        .child(row().ml(-10.0).child(small(k, "world-shots-refresh", i18n::display("common.actions.refresh"), |s, _| {
            reload(s, true);
        })));
    match &shots.load {
        Load::Idle | Load::Loading => return body.child(Spinner::new().build(k)),
        Load::Failed(error) => return body.child(note(k, error)),
        Load::Ready => {}
    }
    if shots.scanning {
        body = body.child(note(k, &i18n::display("dialog.screenshot_metadata.scanning")));
    }
    let grid = row().w_full().flex_wrap().gap(6.0).children(shots.found.iter().enumerate().map(|(at, shot)| {
        picture(k, shot, 136.0, 78.0, SurfaceFit::Fill)
            .key(format!("world-shot-{}", shot.path))
            .role("button")
            .label(shot.name.clone())
            .on_press(move |s: &mut State| s.features.worldview.shots.preview = Some(at))
    }));
    body.child(grid)
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let shots = &s.features.worldview.shots;
    let Some(shot) = shots.preview.and_then(|at| shots.found.get(at)) else {
        return;
    };
    let path = shot.path.clone();
    let file = path.clone();
    Dialog::new("world-shot", shot.name.clone())
        .open(true)
        .width(720.0)
        .fit()
        .child(
            col()
                .px(16.0)
                .pb(16.0)
                .w_full()
                .gap(8.0)
                .child(picture(k, shot, 660.0, 371.0, SurfaceFit::Fit))
                .child(note(k, &path))
                .child(row().ml(-10.0).child(small(k, "world-shot-page", i18n::display("dialog.screenshot_metadata.header"), move |s, tx| {
                    s.features.worldview.shots.preview = None;
                    open_screenshots(s, Open::Path(file.clone()), tx);
                }))),
        )
        .on_close(|s: &mut State| s.features.worldview.shots.preview = None)
        .build(k, layer);
}
