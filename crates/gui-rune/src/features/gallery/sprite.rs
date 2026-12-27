//! Animated emoji: one picture holding a sheet of frames, stepped through in
//! place.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use rune::{Beat, Easing, El, Pixels, Sequence, StepPosition, SurfaceFit, el};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The side of one frame before the whole thing is scaled to the tile.
const CELL: f32 = 128.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Sheet {
    pub frames: u32,
    pub fps: u32,
    pub ping_pong: bool,
}

impl Sheet {
    /// The sheet a file describes, if it moves.
    pub fn of(file: &Value) -> Option<Self> {
        let number = |key: &str| {
            let field = file.get(key)?;
            field.as_u64().or_else(|| field.as_str()?.parse().ok())
        };
        let frames = number("frames").filter(|frames| *frames > 1)?.min(64) as u32;
        let fps = number("framesOverTime").filter(|fps| *fps > 0).unwrap_or(15).min(64) as u32;
        let ping_pong = file.get("loopStyle").and_then(Value::as_str) == Some("pingpong");
        Some(Self { frames, fps, ping_pong })
    }

    pub fn per_line(self) -> u32 {
        match self.frames {
            0..=4 => 2,
            5..=16 => 4,
            _ => 8,
        }
    }

    /// The frames in the order one loop shows them.
    fn order(self) -> Vec<u32> {
        let mut order: Vec<u32> = (0..self.frames).collect();
        if self.ping_pong {
            order.extend((0..self.frames).rev());
        }
        order
    }

    /// Keyframes that jump from frame to frame. Kept for the life of the app:
    /// there is one per kind of sheet.
    fn beats(self) -> &'static [Beat] {
        static MADE: Mutex<Option<HashMap<Sheet, &'static [Beat]>>> = Mutex::new(None);
        let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
        made.get_or_insert_default().entry(self).or_insert_with(|| {
            let order = self.order();
            let step = 1.0 / f64::from(self.fps);
            let beat = |at: usize, frame: u32| {
                let line = self.per_line();
                Beat::new(at as f64 * step)
                    .translate(-((frame % line) as f32) * CELL, -((frame / line) as f32) * CELL)
                    .easing(Easing::Steps(1, StepPosition::End))
            };
            let mut beats: Vec<Beat> =
                order.iter().enumerate().map(|(at, &frame)| beat(at, frame)).collect();
            beats.push(beat(order.len(), order[order.len() - 1]));
            beats.leak()
        })
    }
}

/// The moving picture, `side` points square.
pub fn view(pixels: &Pixels, sheet: Sheet, side: f32) -> El {
    let whole = CELL * sheet.per_line() as f32;
    let moving = el()
        .absolute(0.0, 0.0)
        .size(whole, whole)
        .pixels_fit(pixels, SurfaceFit::Fill)
        .sequence(Sequence::new(sheet.beats()).repeating());
    el().size(side, side).center().child(
        el().size(CELL, CELL).clip_rounded(0.0).scale(side / CELL).child(moving),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
    use rune::{Cx, Env, Runtime};
    use serde_json::json;

    use super::*;

    #[test]
    fn a_still_file_has_no_sheet_and_ping_pong_runs_back() {
        assert_eq!(Sheet::of(&json!({"frames": 1})), None);
        let sheet = Sheet::of(&json!({"frames": 3, "loopStyle": "pingpong"})).unwrap();
        assert_eq!((sheet.fps, sheet.per_line()), (15, 2));
        assert_eq!(sheet.order(), [0, 1, 2, 2, 1, 0]);
        assert_eq!(sheet.beats().len(), 7);
    }

    /// Red, green, blue and white frames, two a second.
    fn four_colors(_: &(), _: &mut Cx<()>) -> El {
        let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
        let bytes: Vec<u8> = (0..16 * 16)
            .flat_map(|at| {
                let [r, g, b] = colors[at / 16 / 8 * 2 + at % 16 / 8];
                [r, g, b, 255]
            })
            .collect();
        let image = rune::ImageCache::new(Arc::new(|| {})).rgba(16, 16, bytes);
        let sheet = Sheet { frames: 4, fps: 2, ping_pong: false };
        el().size(64.0, 64.0).child(view(image.pixels(), sheet, 64.0))
    }

    #[test]
    fn an_animated_emoji_moves_from_frame_to_frame() {
        let Ok(gpu) = Gpu::try_new(Gpu::instance(), None) else { return };
        let mut renderer = Renderer::try_new(&gpu.device, OFFSCREEN_FORMAT).unwrap();
        let target = Offscreen::new(&gpu.device, 64, 64);
        let mut window = Runtime::new((), four_colors, (64.0, 64.0), Env::new(true, 1.0));
        let mut middle = |later: f64| {
            window.frame(later);
            renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut window);
            let pixels = target.read(&gpu.device);
            let from = (32 * 64 + 32) * 4;
            [pixels[from], pixels[from + 1], pixels[from + 2]]
        };
        assert_eq!(middle(0.0), [255, 0, 0]);
        assert_eq!(middle(0.75), [0, 255, 0]);
        assert_eq!(middle(0.5), [0, 0, 255]);
        assert_eq!(middle(0.5), [255, 255, 255]);
        assert_eq!(middle(0.5), [255, 0, 0], "and round again");
    }
}
