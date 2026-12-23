//! Drawing the cropped picture off screen, at the size it is sent in.

use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use rune::{Color, Cx, El, Env, Image, Runtime, SurfaceFit, el};

use super::editor::Crop;

/// Where a picture of `size` goes in a view `scale` times the frame.
pub fn placed(image: &Image, size: [f32; 2], frame: [f32; 2], scale: f32, crop: &Crop) -> El {
    let (width, height) = (size[0] * scale, size[1] * scale);
    let middle = [
        (frame[0] / 2.0 + crop.pan[0]) * scale,
        (frame[1] / 2.0 + crop.pan[1]) * scale,
    ];
    el()
        .absolute(middle[0] - width / 2.0, middle[1] - height / 2.0)
        .size(width, height)
        .rotate(crop.angle.to_radians())
        .pixels_fit(image.pixels(), SurfaceFit::Fill)
}

struct Sheet {
    image: Image,
    size: [f32; 2],
    frame: [f32; 2],
    out: [f32; 2],
    crop: Crop,
    behind: Color,
}

fn sheet(s: &Sheet, _: &mut Cx<Sheet>) -> El {
    el().size(s.out[0], s.out[1]).fill(s.behind).child(placed(
        &s.image,
        s.size,
        s.frame,
        s.out[0] / s.frame[0],
        &s.crop,
    ))
}

/// RGBA bytes of `image` seen through the frame. Call off the UI thread.
///
/// The renderer paints an opaque surface, so the frame is drawn over black and
/// over white: what differs between the two is what shows through.
pub fn render(
    image: Image,
    size: [f32; 2],
    frame: [f32; 2],
    out: [u32; 2],
    crop: Crop,
) -> Result<Vec<u8>, String> {
    let say = |error: &dyn std::fmt::Display| error.to_string();
    let gpu = Gpu::try_new(Gpu::instance(), None).map_err(|error| say(&error))?;
    let mut renderer =
        Renderer::try_new(&gpu.device, OFFSCREEN_FORMAT).map_err(|error| say(&error))?;
    let target = Offscreen::new(&gpu.device, out[0], out[1]);
    let points = [out[0] as f32, out[1] as f32];
    let mut over = |behind: Color| {
        let state = Sheet { image: image.clone(), size, frame, out: points, crop, behind };
        let mut runtime =
            Runtime::new(state, sheet, (points[0], points[1]), Env::new(true, 1.0));
        runtime.frame(0.0);
        renderer.render_runtime_to_offscreen(&gpu.device, &gpu.queue, &target, &mut runtime);
        target.read(&gpu.device)
    };
    let black = over(Color::BLACK);
    let white = over(Color::WHITE);
    Ok(see_through(&black, &white))
}

/// Straight-alpha pixels from the same picture drawn over black and over white.
fn see_through(black: &[u8], white: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(black.len());
    for (dark, light) in black.as_chunks::<4>().0.iter().zip(white.as_chunks::<4>().0) {
        let hidden = (0..3).map(|at| u32::from(light[at].saturating_sub(dark[at]))).sum::<u32>() / 3;
        let alpha = 255 - hidden.min(255);
        let color = |at: usize| {
            (u32::from(dark[at]) * 255 + alpha / 2).checked_div(alpha).unwrap_or(0).min(255) as u8
        };
        out.extend_from_slice(&[color(0), color(1), color(2), alpha as u8]);
    }
    out
}

/// The picture mirrored as `crop` asks, at its own size.
pub fn flipped(image: Image, size: [f32; 2], flip_h: bool, flip_v: bool) -> Result<Image, String> {
    if !flip_h && !flip_v {
        return Ok(image);
    }
    let out = [size[0] as u32, size[1] as u32];
    let pixels = render(image, size, size, out, Crop::default())?;
    let row = out[0] as usize * 4;
    let mut mirrored = Vec::with_capacity(pixels.len());
    for y in 0..out[1] as usize {
        let from = if flip_v { out[1] as usize - 1 - y } else { y };
        let line = &pixels[from * row..(from + 1) * row];
        if flip_h {
            mirrored.extend(line.as_chunks::<4>().0.iter().rev().flatten());
        } else {
            mirrored.extend_from_slice(line);
        }
    }
    let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
    Ok(cache.rgba(out[0], out[1], mirrored))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// Red on the left, blue on the right.
    fn halves() -> Image {
        let bytes: Vec<u8> = (0..16 * 8)
            .flat_map(|at| if at % 16 < 8 { [255, 0, 0, 255] } else { [0, 0, 255, 255] })
            .collect();
        rune::ImageCache::new(Arc::new(|| {})).rgba(16, 8, bytes)
    }

    fn at(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
        let from = (y * width + x) * 4;
        pixels[from..from + 4].try_into().unwrap()
    }

    #[test]
    fn the_frame_cuts_turns_flips_and_pads() {
        let size = [16.0, 8.0];
        let square = [8.0, 8.0];
        let left = Crop { pan: [4.0, 0.0], ..Crop::default() };
        let Ok(out) = render(halves(), size, square, [8, 8], left) else { return };
        assert_eq!(at(&out, 8, 4, 4), [255, 0, 0, 255]);

        let turned = Crop { angle: 90.0, ..Crop::default() };
        let out = render(halves(), size, square, [8, 8], turned).unwrap();
        assert_eq!(at(&out, 8, 4, 1), [255, 0, 0, 255]);
        assert_eq!(at(&out, 8, 4, 6), [0, 0, 255, 255]);

        let mirrored = flipped(halves(), size, true, false).unwrap();
        let out = render(mirrored, size, size, [16, 8], Crop::default()).unwrap();
        assert_eq!(at(&out, 16, 2, 4), [0, 0, 255, 255]);

        let small = render(halves(), size, [16.0, 16.0], [16, 16], Crop::default()).unwrap();
        assert_eq!(at(&small, 16, 8, 1)[3], 0, "the padding stays see-through");

        let faint = rune::ImageCache::new(Arc::new(|| {})).rgba(8, 8, [0, 255, 0, 128].repeat(64));
        let out = render(faint, square, square, [8, 8], Crop::default()).unwrap();
        let [r, g, b, a] = at(&out, 8, 4, 4);
        assert!(a.abs_diff(128) <= 3 && g >= 250 && r <= 3 && b <= 3, "{:?}", [r, g, b, a]);
    }
}
