//! The upload editor's state and crop geometry. The frame is measured in source
//! pixels, so the preview and the upload are the same picture at two sizes.

use std::sync::Arc;

use super::Job;
use crate::gallery::UploadTarget;

pub const ZOOM_MIN: f32 = 0.3;
pub const ZOOM_MAX: f32 = 5.0;
pub const ZOOM_STEP: f32 = 1.2;
/// The widest picture that is sent.
const OUTPUT_MAX: f32 = 4096.0;

pub fn aspect(target: UploadTarget) -> f32 {
    match target {
        UploadTarget::Gallery => 4.0 / 3.0,
        UploadTarget::Prints => 16.0 / 9.0,
        UploadTarget::Icons | UploadTarget::Emojis | UploadTarget::Stickers => 1.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crop {
    pub zoom: f32,
    /// From the frame's middle to the picture's, in source pixels.
    pub pan: [f32; 2],
    /// Degrees, clockwise.
    pub angle: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    /// The picture may be smaller than the frame, leaving it see-through.
    pub fit: bool,
    /// The frame's size as a share of the largest one of its shape.
    pub frame_scale: f32,
}

impl Default for Crop {
    fn default() -> Self {
        Self { zoom: 1.0, pan: [0.0; 2], angle: 0.0, flip_h: false, flip_v: false, fit: false, frame_scale: 1.0 }
    }
}

fn quarter(angle: f32) -> bool {
    (angle / 90.0 - (angle / 90.0).round()).abs() < 1e-3
}

/// The largest frame of this shape inside the picture, unrotated.
fn cover(size: [f32; 2], aspect: f32) -> [f32; 2] {
    let width = size[0].min(size[1] * aspect);
    [width, width / aspect]
}

fn turned(frame: [f32; 2], angle: f32) -> [f32; 2] {
    let (sin, cos) = angle.to_radians().sin_cos();
    let (sin, cos) = (sin.abs(), cos.abs());
    [frame[0] * cos + frame[1] * sin, frame[0] * sin + frame[1] * cos]
}

impl Crop {
    /// Whether the frame may reach past the picture.
    fn padded(&self) -> bool {
        self.fit && quarter(self.angle)
    }

    /// The zoom a tilted picture needs to cover the whole frame.
    fn need(&self, size: [f32; 2], aspect: f32) -> f32 {
        let need = turned(cover(size, aspect), self.angle);
        (need[0] / size[0]).max(need[1] / size[1])
    }

    pub fn min_zoom(&self, size: [f32; 2], aspect: f32) -> f32 {
        if self.padded() {
            return ZOOM_MIN;
        }
        let least = if self.fit { ZOOM_MIN } else { 1.0 };
        least.max(self.need(size, aspect) * self.frame_scale)
    }

    /// Sizes the frame. It stops where the picture ends rather than zooming in.
    pub fn resize(&mut self, scale: f32, least: f32, size: [f32; 2], aspect: f32) {
        let most = if self.padded() {
            1.0
        } else {
            (self.zoom / self.need(size, aspect)).min(1.0)
        };
        self.frame_scale = scale.clamp(least.min(most), most);
    }

    /// Zooms while the point of the picture under `at` stays put. `at` is in
    /// screen points from the frame's middle, `scale` in points per source pixel.
    pub fn zoom_at(&mut self, factor: f32, at: [f32; 2], scale: f32, size: [f32; 2], aspect: f32) {
        let before = self.zoom;
        let min = self.min_zoom(size, aspect);
        self.zoom = (before * factor).clamp(min, ZOOM_MAX.max(min * ZOOM_STEP));
        let shift = 1.0 - before / self.zoom;
        for axis in 0..2 {
            self.pan[axis] -= at[axis] / scale * shift;
        }
        self.clamp(size, aspect);
    }

    /// The frame in source pixels.
    pub fn frame(&self, size: [f32; 2], aspect: f32) -> [f32; 2] {
        let cover = cover(size, aspect);
        let scale = self.frame_scale / self.zoom;
        [cover[0] * scale, cover[1] * scale]
    }

    /// Keeps zoom and pan inside what the frame may show.
    pub fn clamp(&mut self, size: [f32; 2], aspect: f32) {
        let min = self.min_zoom(size, aspect);
        self.zoom = self.zoom.clamp(min, ZOOM_MAX.max(min * ZOOM_STEP));
        let need = turned(self.frame(size, aspect), self.angle);
        let (sin, cos) = self.angle.to_radians().sin_cos();
        // In the picture's own axes.
        let mut local = [
            self.pan[0] * cos + self.pan[1] * sin,
            -self.pan[0] * sin + self.pan[1] * cos,
        ];
        for axis in 0..2 {
            let slack = (size[axis] - need[axis]) / 2.0;
            let room = if self.padded() { slack.abs() } else { slack.max(0.0) };
            local[axis] = local[axis].clamp(-room, room);
        }
        self.pan = [local[0] * cos - local[1] * sin, local[0] * sin + local[1] * cos];
    }

    /// Whether the upload can be the file as it is.
    pub fn untouched(&self, size: [f32; 2], aspect: f32) -> bool {
        self.zoom == 1.0
            && self.frame_scale == 1.0
            && self.angle == 0.0
            && !self.flip_h
            && !self.flip_v
            && (size[0] / size[1] - aspect).abs() < 0.001
    }

    /// The size of the picture that is sent.
    pub fn output(&self, size: [f32; 2], aspect: f32) -> [u32; 2] {
        let frame = self.frame(size, aspect);
        let scale = (OUTPUT_MAX / frame[0].max(frame[1])).min(1.0);
        [
            (frame[0] * scale).round().max(1.0) as u32,
            (frame[1] * scale).round().max(1.0) as u32,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct Editor {
    pub job: Job,
    /// Width over height.
    pub aspect: f32,
    /// Tells a late answer from the one that is open.
    pub ticket: u64,
    /// The picked file.
    pub source: Arc<Vec<u8>>,
    pub original: rune::Image,
    /// `original` after the flips.
    pub shown: rune::Image,
    pub size: [f32; 2],
    pub crop: Crop,
    /// The pan when a drag began.
    pub grab: [f32; 2],
    /// The frame's size or the angle when a drag began.
    pub grab_value: f32,
    pub angle_field: rune_kit::NumberFieldState,
    pub note: rune::TextEdit,
    pub crop_border: bool,
    pub sending: bool,
}

impl Editor {
    pub fn new(
        job: Job,
        aspect: f32,
        ticket: u64,
        source: Vec<u8>,
        image: rune::Image,
        size: [f32; 2],
    ) -> Self {
        let mut editor = Self {
            job,
            aspect,
            ticket,
            source: Arc::new(source),
            shown: image.clone(),
            original: image,
            size,
            crop: Crop::default(),
            grab: [0.0; 2],
            grab_value: 0.0,
            angle_field: rune_kit::NumberFieldState::new(Some(0.0)),
            note: rune::TextEdit::new(String::new()),
            crop_border: true,
            sending: false,
        };
        editor.clamp();
        editor
    }

    pub fn clamp(&mut self) {
        let (size, aspect) = (self.size, self.aspect);
        self.crop.clamp(size, aspect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [1600.0, 900.0];

    #[test]
    fn the_frame_is_the_largest_that_fits() {
        let crop = Crop::default();
        assert_eq!(crop.frame(SIZE, 1.0), [900.0, 900.0]);
        assert_eq!(crop.output(SIZE, 1.0), [900, 900]);
    }

    #[test]
    fn panning_stops_at_the_edges() {
        let mut crop = Crop { pan: [5000.0, 5000.0], ..Crop::default() };
        crop.clamp(SIZE, 1.0);
        assert_eq!(crop.pan, [350.0, 0.0]);
    }

    #[test]
    fn a_tilted_picture_has_to_cover_the_frame() {
        let crop = Crop { angle: 45.0, ..Crop::default() };
        let mut zoomed = crop;
        zoomed.clamp(SIZE, 1.0);
        assert!((zoomed.zoom - 2.0_f32.sqrt()).abs() < 1e-4);
    }

    #[test]
    fn fit_mode_may_shrink_the_picture_inside_the_frame() {
        let mut crop = Crop { fit: true, zoom: 0.1, ..Crop::default() };
        crop.clamp(SIZE, 1.0);
        assert_eq!(crop.zoom, ZOOM_MIN);
    }

    #[test]
    fn a_smaller_frame_cuts_a_smaller_piece_and_pans_further() {
        let mut crop = Crop::default();
        crop.resize(0.5, 0.1, SIZE, 1.0);
        assert_eq!(crop.output(SIZE, 1.0), [450, 450]);
        crop.pan = [5000.0, 5000.0];
        crop.clamp(SIZE, 1.0);
        assert_eq!(crop.pan, [575.0, 225.0]);
        assert!(!crop.untouched(SIZE, 16.0 / 9.0));
    }

    #[test]
    fn a_tilted_picture_limits_the_frame_instead_of_zooming() {
        let mut crop = Crop { angle: 45.0, zoom: 1.0, frame_scale: 0.5, ..Crop::default() };
        crop.resize(1.0, 0.1, SIZE, 1.0);
        assert!((crop.frame_scale - 0.5_f32.sqrt()).abs() < 1e-4);
        assert_eq!(crop.zoom, 1.0);
    }

    #[test]
    fn zooming_keeps_the_pointed_spot() {
        let mut crop = Crop::default();
        crop.zoom_at(2.0, [100.0, 0.0], 0.5, SIZE, 1.0);
        assert_eq!((crop.zoom, crop.pan), (2.0, [-100.0, 0.0]));
    }
}
