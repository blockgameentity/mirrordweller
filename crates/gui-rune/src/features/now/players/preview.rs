//! The world's picture over the whole window, to zoom and pan.

use std::fmt;

use rune::{El, SurfaceFit, el};
use rune_kit::{ImageZoom, Kit, Preview};

use crate::state::State;
use crate::ui::icons;

/// The preview's zoom and the window it covers. A copied state starts fitted.
#[derive(Default)]
pub struct Zoom {
    full: ImageZoom,
    window: [f32; 2],
}

impl Clone for Zoom {
    fn clone(&self) -> Self {
        Self { window: self.window, ..Self::default() }
    }
}

impl fmt::Debug for Zoom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Zoom")
    }
}

fn close(s: &mut State) {
    s.features.now.players.preview = None;
    s.features.now.players.zoom.full.reset();
}

pub fn full_screen(s: &State, k: &Kit, layer: &mut Vec<El>, url: &str) {
    let zoom = &s.features.now.players.zoom;
    layer.push(el().key("players-preview-window").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).on_layout(
        |s: &mut State, rect: [f32; 4]| {
            let window = &mut s.features.now.players.zoom.window;
            if *window != [rect[2], rect[3]] {
                *window = [rect[2], rect[3]];
            }
        },
    ));
    let Some(pixels) = crate::features::now::decorations::picture(s, url, 2048.0) else {
        layer.push(
            el().key("players-preview-loading")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .fill(k.c.page.alpha(0.9))
                .on_press(close)
                .child(rune_kit::Spinner::new().build(k)),
        );
        return;
    };
    layer.push(
        el().key("players-preview-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(k.c.scrim)
            .on_press(close),
    );
    let (width, height) = pixels.size();
    let window = if zoom.window[0] > 0.0 { zoom.window } else { [1280.0, 800.0] };
    let picture = el().pixels_fit(&pixels, SurfaceFit::Fit);
    let preview = Preview::new(
        |s: &mut State| &mut s.features.now.players.zoom.full,
        [width as f32, height as f32],
        picture,
    )
    .icons(&icons::MINUS, &icons::PLUS)
    .on_close(|s: &mut State, _| close(s))
    // Steps land at once: there is no frame hook to run a glide from.
    .build(&zoom.full, k, window, true);
    layer.push(preview);
}
