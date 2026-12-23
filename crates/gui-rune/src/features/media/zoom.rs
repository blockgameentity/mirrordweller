//! Zoom for a large picture: in a pane, and over the whole window. The gallery
//! and inventory viewers use it too.

use std::fmt;

use rune::{El, SurfaceFit, el};
use rune_kit::{ImageZoom, Kit, Preview, Stage, StageZoom};

use crate::state::State;
use crate::ui::icons;

/// One viewer's zoom. A copy of the state starts unzoomed.
#[derive(Default)]
pub struct Zoom {
    pub pane: StageZoom,
    pub full: ImageZoom,
    pub pane_size: [f32; 2],
    pub window: [f32; 2],
}

impl Clone for Zoom {
    fn clone(&self) -> Self {
        Self { pane_size: self.pane_size, window: self.window, ..Self::default() }
    }
}

impl fmt::Debug for Zoom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Zoom")
    }
}

impl Zoom {
    /// Fits the picture again, as when another one is shown.
    pub fn reset(&mut self) {
        self.pane = StageZoom::default();
        self.full.reset();
    }
}

fn natural(image: &rune::Image) -> [f32; 2] {
    image.size().map_or([1600.0, 900.0], |[w, h]| [w as f32, h as f32])
}

/// The picture fitted in a pane that wheel and drag zoom and pan.
pub fn pane(
    k: &Kit,
    zoom: &Zoom,
    lens: impl for<'a> Fn(&'a mut State) -> &'a mut Zoom + 'static + Clone,
    image: &rune::Image,
) -> El {
    let measure = lens.clone();
    let size = zoom.pane_size;
    let mut out = el().w_full().h_full().min_h(0.0).clip_soft(8.0).on_layout(
        move |s: &mut State, rect: [f32; 4]| {
            let zoom = measure(s);
            if (zoom.pane_size[0] - rect[2]).abs() > 0.5
                || (zoom.pane_size[1] - rect[3]).abs() > 0.5
            {
                zoom.pane_size = [rect[2], rect[3]];
            }
        },
    );
    if size[0] > 0.0 && size[1] > 0.0 {
        let picture = el().pixels_fit(image.pixels(), SurfaceFit::Fit);
        out = out.child(
            Stage::new(move |s: &mut State| &mut lens(s).pane, natural(image), picture)
                .icons(&icons::PLUS, &icons::MINUS, &icons::MINIMIZE2)
                .build(&zoom.pane, k, size),
        );
    }
    out
}

/// The picture over the whole window.
pub fn full_screen(
    k: &Kit,
    layer: &mut Vec<El>,
    zoom: &Zoom,
    lens: impl for<'a> Fn(&'a mut State) -> &'a mut Zoom + 'static + Clone,
    image: &rune::Image,
    close: impl Fn(&mut State) + 'static,
    key: impl Fn(&mut State, &rune::KeyEvent, &mut rune::Tx) -> bool + 'static,
) {
    let measure = lens.clone();
    layer.push(el().key("zoom-window").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).on_layout(
        move |s: &mut State, rect: [f32; 4]| {
            let zoom = measure(s);
            if zoom.window != [rect[2], rect[3]] {
                zoom.window = [rect[2], rect[3]];
            }
        },
    ));
    let window =
        if zoom.window[0] > 0.0 { zoom.window } else { [1280.0, 800.0] };
    let picture = el().pixels_fit(image.pixels(), SurfaceFit::Fit);
    layer.push(
        el().key("zoom-backdrop").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(k.c.page),
    );
    let preview = Preview::new(
        move |s: &mut State| &mut lens(s).full,
        natural(image),
        picture,
    )
    .icons(&icons::MINUS, &icons::PLUS)
    .on_close(move |s: &mut State, _| close(s))
    .on_key(key)
    // Steps land at once: there is no frame hook to run a glide from.
    .build(&zoom.full, k, window, true);
    layer.push(preview);
}
