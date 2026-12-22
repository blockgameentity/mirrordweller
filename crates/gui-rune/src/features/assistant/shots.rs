//! The screenshots a reply found: thumbnails, a closer look and the way to the
//! Screenshots page.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use rune::{El, ImageCache, SurfaceFit, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit};
use vrcx_0_core::screenshots::ScreenshotLibraryImage;

use super::panel;
use super::wire::Screenshots;
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::icons;

#[derive(Clone)]
struct Shot {
    path: String,
    name: String,
    image: Option<Arc<rune::Image>>,
}

/// The thumbnails read so far, by the file names asked for.
#[derive(Clone, Default)]
pub struct Shots {
    found: HashMap<String, Vec<Shot>>,
    /// The path of the one being looked at.
    preview: Option<String>,
}

impl fmt::Debug for Shots {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shots").field("strips", &self.found.len()).finish()
    }
}

/// Reads the pictures of one strip, once.
fn load(s: &mut State, ids: Vec<String>) {
    let key = ids.join("\n");
    let shots = &mut s.features.assistant.chat.shots;
    if shots.found.contains_key(&key) {
        return;
    }
    shots.found.insert(key.clone(), Vec::new());
    s.backend.blocking(
        "app__get_screenshots_by_file_names",
        move |host| {
            let images: Vec<ScreenshotLibraryImage> =
                host.screenshots().by_file_names(&ids).map_err(|error| error.to_string())?;
            let app = host.app().clone();
            let cache = ImageCache::new(Arc::new(move || app.update(|_s, _tx| {})));
            Ok::<_, String>(
                images
                    .into_iter()
                    .map(|image| {
                        let bytes = std::fs::read(&image.path).ok();
                        Shot {
                            image: bytes.map(|b| Arc::new(cache.load_scaled(b, 420.0, 2.0))),
                            path: image.path,
                            name: image.file_name,
                        }
                    })
                    .collect::<Vec<_>>(),
            )
        },
        move |s, result, _tx| {
            let shots = &mut s.features.assistant.chat.shots;
            match result {
                Ok(found) => {
                    shots.found.insert(key, found);
                }
                Err(error) => {
                    shots.found.remove(&key);
                    s.ui.toasts.error(error);
                }
            }
        },
    );
}

fn picture(k: &Kit, shot: &Shot, width: f32, height: f32) -> El {
    let ready = shot.image.as_ref().filter(|i| i.is_ready() && i.error().is_none());
    let frame = col().size(width, height).radius(6.0);
    match ready {
        Some(image) => frame.pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => frame.fill(k.c.surface_raised).center().child(
            text(shot.name.clone()).font(k.ty.small).color(k.c.text_faint).truncate().max_w(width),
        ),
    }
}

fn to_page(s: &mut State, tx: &mut rune::Tx) {
    panel::close(s);
    crate::shell::go(s, Route::ScreenshotMetadata, tx);
}

pub fn strip(s: &State, k: &Kit, found: &Screenshots) -> El {
    let ids = found.ids.clone();
    let loaded = s.features.assistant.chat.shots.found.get(&ids.join("\n"));
    let mut grid = row().w_full().gap(6.0).flex_wrap();
    for shot in loaded.into_iter().flatten() {
        let path = shot.path.clone();
        grid = grid.child(
            picture(k, shot, 104.0, 60.0)
                .key(format!("shot-{}", shot.path))
                .role("button")
                .label(shot.name.clone())
                .focusable(true)
                .on_press(move |s: &mut State| {
                    s.features.assistant.chat.shots.preview = Some(path.clone());
                }),
        );
    }
    let total = found.total.to_string();
    col()
        .key(format!("shots-{}", ids.first().map_or("", String::as_str)))
        .w_full()
        .min_h(64.0)
        .gap(6.0)
        .on_mount(move |s: &mut State, _tx| load(s, ids.clone()))
        .child(grid)
        .child(
            Button::new(i18n::display_with(
                "assistant.screenshots.view_all",
                &[("count", &total)],
            ))
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .icon(&icons::IMAGES)
            .on_press_tx(to_page)
            .build(k)
            .key("shots-all")
            .self_start(),
        )
}

/// The dialog for the screenshot being looked at.
pub fn preview(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let shots = &s.features.assistant.chat.shots;
    let Some(path) = &shots.preview else { return };
    let Some(shot) = shots.found.values().flatten().find(|shot| shot.path == *path) else { return };
    let close = |s: &mut State| s.features.assistant.chat.shots.preview = None;
    Dialog::new("assistant-shot", shot.name.clone())
        .open(true)
        .width(640.0)
        .child(picture(k, shot, 592.0, 333.0))
        .child(
            row().w_full().child(rune::spacer()).child(
                Button::new(i18n::t("ui.assistant.open_screenshots", "Open Screenshots page"))
                    .variant(ButtonVariant::Neutral)
                    .on_press_tx(move |s: &mut State, tx| {
                        close(s);
                        to_page(s, tx);
                    })
                    .build(k),
            ),
        )
        .on_close(close)
        .build(k, layer);
}
