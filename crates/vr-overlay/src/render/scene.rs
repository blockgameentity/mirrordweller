use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tiny_skia::{
    FillRule, FilterQuality, Mask, Paint, Pattern, Pixmap, PixmapPaint, Rect, SpreadMode, Transform,
};

use crate::{AvatarBitmap, Color, OverlaySize, RgbaFrame};

use super::canvas::{
    blit_alpha_mask, blit_color_rgba, draw_favorite_star, fill_rounded_rect, mask_rounded_rect,
    new_pixmap, pixmap_to_frame, rounded_rect_path, stroke_rounded_rect_inset, PixelClip, RectF,
};

const ALPHA_ATLAS_INITIAL_SIZE: u32 = 512;
const ALPHA_ATLAS_MAX_SIZE: u32 = 2048;
const COLOR_ATLAS_INITIAL_SIZE: u32 = 256;
const COLOR_ATLAS_MAX_SIZE: u32 = 1024;
const ATLAS_PADDING: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl SceneRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn empty() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        }
    }

    pub fn intersect(self, other: Self) -> Self {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.w).min(other.x + other.w);
        let y1 = (self.y + self.h).min(other.y + other.h);
        Self {
            x: x0,
            y: y0,
            w: (x1 - x0).max(0.0),
            h: (y1 - y0).max(0.0),
        }
    }

    pub(super) fn to_rect_f(self) -> RectF {
        RectF::new(self.x, self.y, self.w, self.h)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum QuadKind {
    /// SDF rounded rectangle (filled if `border_width == 0`, inset-stroked if `> 0`).
    RoundedRect = 0,
    /// 5-point favorite star (24x24 viewBox geometry).
    Star = 1,
    /// Monochrome alpha glyph from the R8 glyph atlas, tinted by `color`.
    GlyphAlpha = 2,
    /// Straight RGBA color glyph from the RGBA glyph atlas, alpha modulated by `color.a`.
    GlyphColor = 3,
    /// Embedded image from `OverlayScene::images`, optionally clipped to a rounded rect.
    Image = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawQuad {
    pub rect: SceneRect,
    pub clip: SceneRect,
    pub clip_radius: f32,
    pub radius: f32,
    pub border_width: f32,
    pub color: Color,
    pub uv: [f32; 4],
    pub kind: QuadKind,
    pub image_index: u32,
}

impl DrawQuad {
    pub fn rounded_rect(
        rect: SceneRect,
        radius: f32,
        color: Color,
        clip: SceneRect,
        clip_radius: f32,
    ) -> Self {
        Self {
            rect,
            clip,
            clip_radius,
            radius,
            border_width: 0.0,
            color,
            uv: [0.0; 4],
            kind: QuadKind::RoundedRect,
            image_index: 0,
        }
    }

    pub fn rounded_rect_stroke(
        rect: SceneRect,
        radius: f32,
        border_width: f32,
        color: Color,
        clip: SceneRect,
        clip_radius: f32,
    ) -> Self {
        Self {
            rect,
            clip,
            clip_radius,
            radius,
            border_width,
            color,
            uv: [0.0; 4],
            kind: QuadKind::RoundedRect,
            image_index: 0,
        }
    }

    pub fn star(rect: SceneRect, color: Color, clip: SceneRect, clip_radius: f32) -> Self {
        Self {
            rect,
            clip,
            clip_radius,
            radius: 0.0,
            border_width: 0.0,
            color,
            uv: [0.0; 4],
            kind: QuadKind::Star,
            image_index: 0,
        }
    }

    pub fn glyph_alpha(
        rect: SceneRect,
        uv: [f32; 4],
        color: Color,
        clip: SceneRect,
        clip_radius: f32,
    ) -> Self {
        Self {
            rect,
            clip,
            clip_radius,
            radius: 0.0,
            border_width: 0.0,
            color,
            uv,
            kind: QuadKind::GlyphAlpha,
            image_index: 0,
        }
    }

    pub fn glyph_color(
        rect: SceneRect,
        uv: [f32; 4],
        opacity: u8,
        clip: SceneRect,
        clip_radius: f32,
    ) -> Self {
        Self {
            rect,
            clip,
            clip_radius,
            radius: 0.0,
            border_width: 0.0,
            color: Color::rgba(255, 255, 255, opacity),
            uv,
            kind: QuadKind::GlyphColor,
            image_index: 0,
        }
    }

    pub fn image(
        rect: SceneRect,
        image_index: u32,
        radius: f32,
        opacity: u8,
        clip: SceneRect,
        clip_radius: f32,
    ) -> Self {
        Self {
            rect,
            clip,
            clip_radius,
            radius,
            border_width: 0.0,
            color: Color::rgba(255, 255, 255, opacity),
            uv: [0.0, 0.0, 1.0, 1.0],
            kind: QuadKind::Image,
            image_index,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    #[serde(with = "crate::model::frame::arc_bytes")]
    pub data: Arc<[u8]>,
}

/// Immutable, cheaply cloneable view of the glyph atlases needed to render an `OverlayScene`.
///
/// GPU backends track `(generation, uploaded_alpha_count, uploaded_color_count)` so steady-state
/// frames perform zero texture uploads, new glyphs upload only the newly appended regions, and
/// backend restarts automatically resynchronize from index 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphAtlasSnapshot {
    pub generation: u64,
    pub alpha_size: (u32, u32),
    pub color_size: (u32, u32),
    pub alpha_regions: Arc<Vec<AtlasRegion>>,
    pub color_regions: Arc<Vec<AtlasRegion>>,
}

impl Default for GlyphAtlasSnapshot {
    fn default() -> Self {
        Self {
            generation: 0,
            alpha_size: (ALPHA_ATLAS_INITIAL_SIZE, ALPHA_ATLAS_INITIAL_SIZE),
            color_size: (COLOR_ATLAS_INITIAL_SIZE, COLOR_ATLAS_INITIAL_SIZE),
            alpha_regions: Arc::new(Vec::new()),
            color_regions: Arc::new(Vec::new()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OverlayScene {
    pub size: OverlaySize,
    pub scale: f32,
    pub quads: Vec<DrawQuad>,
    pub images: Vec<AvatarBitmap>,
    pub atlas: GlyphAtlasSnapshot,
}

impl OverlayScene {
    pub fn empty(size: OverlaySize) -> Self {
        Self {
            size,
            scale: 1.0,
            quads: Vec::new(),
            images: Vec::new(),
            atlas: GlyphAtlasSnapshot::default(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.quads.is_empty()
    }

    pub fn push_image(&mut self, image: AvatarBitmap) -> u32 {
        let index = self.images.len() as u32;
        self.images.push(image);
        index
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    pub font_id: u64,
    pub font_index: u32,
    pub font_size_bits: u32,
    pub glyph_id: u16,
    pub coords_hash: u64,
}

impl GlyphKey {
    pub fn new(
        font_id: u64,
        font_index: u32,
        font_size: f32,
        glyph_id: u16,
        coords_bits: impl IntoIterator<Item = i16>,
    ) -> Self {
        let mut hasher = DefaultHasher::new();
        for coord in coords_bits {
            coord.hash(&mut hasher);
        }
        Self {
            font_id,
            font_index,
            font_size_bits: font_size.to_bits(),
            glyph_id,
            coords_hash: hasher.finish(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GlyphEntry {
    pub region_index: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub is_color: bool,
}

impl GlyphEntry {
    pub fn uv(self, atlas_size: (u32, u32)) -> [f32; 4] {
        let aw = atlas_size.0.max(1) as f32;
        let ah = atlas_size.1.max(1) as f32;
        [
            self.x as f32 / aw,
            self.y as f32 / ah,
            (self.x + self.width) as f32 / aw,
            (self.y + self.height) as f32 / ah,
        ]
    }
}

struct ShelfPacker {
    width: u32,
    height: u32,
    max_size: u32,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
}

impl ShelfPacker {
    fn new(initial_size: u32, max_size: u32) -> Self {
        Self {
            width: initial_size,
            height: initial_size,
            max_size,
            cursor_x: ATLAS_PADDING,
            cursor_y: ATLAS_PADDING,
            row_height: 0,
        }
    }

    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn allocate(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w == 0 || h == 0 {
            return None;
        }
        loop {
            if self.cursor_x + w + ATLAS_PADDING <= self.width
                && self.cursor_y + h + ATLAS_PADDING <= self.height
            {
                let pos = (self.cursor_x, self.cursor_y);
                self.cursor_x += w + ATLAS_PADDING;
                self.row_height = self.row_height.max(h);
                return Some(pos);
            }
            if self.cursor_x > ATLAS_PADDING
                && self.cursor_y + self.row_height + ATLAS_PADDING + h + ATLAS_PADDING
                    <= self.height
                && ATLAS_PADDING + w + ATLAS_PADDING <= self.width
            {
                self.cursor_x = ATLAS_PADDING;
                self.cursor_y += self.row_height + ATLAS_PADDING;
                self.row_height = 0;
                continue;
            }
            if !self.grow() {
                return None;
            }
        }
    }

    fn grow(&mut self) -> bool {
        if self.width >= self.max_size && self.height >= self.max_size {
            return false;
        }
        if self.width <= self.height {
            self.width = (self.width * 2).min(self.max_size);
        } else {
            self.height = (self.height * 2).min(self.max_size);
        }
        true
    }

    fn reset(&mut self, initial_size: u32) {
        self.width = initial_size;
        self.height = initial_size;
        self.cursor_x = ATLAS_PADDING;
        self.cursor_y = ATLAS_PADDING;
        self.row_height = 0;
    }
}

pub struct GlyphAtlas {
    generation: u64,
    alpha_packer: ShelfPacker,
    color_packer: ShelfPacker,
    alpha_regions: Arc<Vec<AtlasRegion>>,
    color_regions: Arc<Vec<AtlasRegion>>,
    entries: HashMap<GlyphKey, GlyphEntry>,
}

impl GlyphAtlas {
    pub fn new() -> Self {
        Self {
            generation: 1,
            alpha_packer: ShelfPacker::new(ALPHA_ATLAS_INITIAL_SIZE, ALPHA_ATLAS_MAX_SIZE),
            color_packer: ShelfPacker::new(COLOR_ATLAS_INITIAL_SIZE, COLOR_ATLAS_MAX_SIZE),
            alpha_regions: Arc::new(Vec::new()),
            color_regions: Arc::new(Vec::new()),
            entries: HashMap::new(),
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn alpha_size(&self) -> (u32, u32) {
        self.alpha_packer.size()
    }

    pub fn color_size(&self) -> (u32, u32) {
        self.color_packer.size()
    }

    pub fn get(&self, key: &GlyphKey) -> Option<GlyphEntry> {
        self.entries.get(key).copied()
    }

    pub fn reset(&mut self) {
        self.generation = self.generation.wrapping_add(1).max(1);
        self.alpha_packer.reset(ALPHA_ATLAS_INITIAL_SIZE);
        self.color_packer.reset(COLOR_ATLAS_INITIAL_SIZE);
        self.alpha_regions = Arc::new(Vec::new());
        self.color_regions = Arc::new(Vec::new());
        self.entries.clear();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_alpha(
        &mut self,
        key: GlyphKey,
        width: u32,
        height: u32,
        left: i32,
        top: i32,
        data: Vec<u8>,
    ) -> Option<GlyphEntry> {
        if let Some(existing) = self.entries.get(&key).copied() {
            return Some(existing);
        }
        if data.len() != (width as usize).saturating_mul(height as usize) {
            return None;
        }
        let (x, y) = match self.alpha_packer.allocate(width, height) {
            Some(pos) => pos,
            None => {
                self.reset();
                self.alpha_packer.allocate(width, height)?
            }
        };
        let regions = Arc::make_mut(&mut self.alpha_regions);
        let region_index = regions.len();
        regions.push(AtlasRegion {
            x,
            y,
            width,
            height,
            data: Arc::from(data),
        });
        let entry = GlyphEntry {
            region_index,
            x,
            y,
            width,
            height,
            left,
            top,
            is_color: false,
        };
        self.entries.insert(key, entry);
        Some(entry)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_color(
        &mut self,
        key: GlyphKey,
        width: u32,
        height: u32,
        left: i32,
        top: i32,
        data: Vec<u8>,
    ) -> Option<GlyphEntry> {
        if let Some(existing) = self.entries.get(&key).copied() {
            return Some(existing);
        }
        if data.len()
            != (width as usize)
                .saturating_mul(height as usize)
                .saturating_mul(4)
        {
            return None;
        }
        let (x, y) = match self.color_packer.allocate(width, height) {
            Some(pos) => pos,
            None => {
                self.reset();
                self.color_packer.allocate(width, height)?
            }
        };
        let regions = Arc::make_mut(&mut self.color_regions);
        let region_index = regions.len();
        regions.push(AtlasRegion {
            x,
            y,
            width,
            height,
            data: Arc::from(data),
        });
        let entry = GlyphEntry {
            region_index,
            x,
            y,
            width,
            height,
            left,
            top,
            is_color: true,
        };
        self.entries.insert(key, entry);
        Some(entry)
    }

    pub fn snapshot(&self) -> GlyphAtlasSnapshot {
        GlyphAtlasSnapshot {
            generation: self.generation,
            alpha_size: self.alpha_packer.size(),
            color_size: self.color_packer.size(),
            alpha_regions: Arc::clone(&self.alpha_regions),
            color_regions: Arc::clone(&self.color_regions),
        }
    }
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self::new()
    }
}

/// Software rasterizer for an `OverlayScene` using `tiny-skia`.
///
/// Used by `WristRenderer`/`HmdRenderer`, unit tests, and as a CPU fallback when a GPU backend
/// is unavailable.
pub fn rasterize_scene(scene: &OverlayScene) -> Result<RgbaFrame, String> {
    let mut pixmap = new_pixmap(scene.size)?;
    let scale = if scene.scale.is_finite() && scene.scale > 0.0 {
        scene.scale
    } else {
        1.0
    };
    let max_w = scene.size.width;
    let max_h = scene.size.height;

    let alpha_w = scene.atlas.alpha_size.0.max(1) as f32;
    let alpha_h = scene.atlas.alpha_size.1.max(1) as f32;
    let color_w = scene.atlas.color_size.0.max(1) as f32;
    let color_h = scene.atlas.color_size.1.max(1) as f32;

    // Tiny cache for clip masks (most consecutive quads share the panel/card clip).
    let mut cached_clip: Option<(i32, i32, i32, i32, u32, Mask)> = None;

    for quad in &scene.quads {
        if quad.color.a == 0 && !matches!(quad.kind, QuadKind::GlyphColor | QuadKind::Image) {
            continue;
        }
        let has_clip = quad.clip.w > 0.0 && quad.clip.h > 0.0;
        let pixel_clip = if has_clip {
            PixelClip::from_rect(quad.clip.to_rect_f(), scale, max_w, max_h)
        } else {
            PixelClip {
                x0: 0,
                y0: 0,
                x1: max_w as i32,
                y1: max_h as i32,
            }
        };
        if pixel_clip.x0 >= pixel_clip.x1 || pixel_clip.y0 >= pixel_clip.y1 {
            continue;
        }

        let mask_ref = if has_clip && quad.clip_radius > 0.01 {
            let key = (
                (quad.clip.x * 16.0).round() as i32,
                (quad.clip.y * 16.0).round() as i32,
                (quad.clip.w * 16.0).round() as i32,
                (quad.clip.h * 16.0).round() as i32,
                (quad.clip_radius * 16.0).round() as u32,
            );
            let cache_hit = cached_clip
                .as_ref()
                .is_some_and(|(x, y, w, h, r, _)| (*x, *y, *w, *h, *r) == key);
            if !cache_hit {
                if let Some(mask) =
                    mask_rounded_rect(max_w, max_h, quad.clip.to_rect_f(), quad.clip_radius, scale)
                {
                    cached_clip = Some((key.0, key.1, key.2, key.3, key.4, mask));
                }
            }
            cached_clip.as_ref().map(|(_, _, _, _, _, m)| m)
        } else {
            None
        };

        match quad.kind {
            QuadKind::RoundedRect => {
                if quad.border_width > 0.0 {
                    stroke_rounded_rect_inset(
                        &mut pixmap,
                        quad.rect.to_rect_f(),
                        quad.radius,
                        quad.border_width,
                        quad.color,
                        scale,
                        mask_ref,
                    );
                } else {
                    fill_rounded_rect(
                        &mut pixmap,
                        quad.rect.to_rect_f(),
                        quad.radius,
                        quad.color,
                        scale,
                        mask_ref,
                    );
                }
            }
            QuadKind::Star => {
                draw_favorite_star(
                    &mut pixmap,
                    quad.rect.x,
                    quad.rect.y,
                    quad.rect.w.min(quad.rect.h),
                    quad.color,
                    scale,
                );
            }
            QuadKind::GlyphAlpha => {
                let ax = (quad.uv[0] * alpha_w).round() as u32;
                let ay = (quad.uv[1] * alpha_h).round() as u32;
                let aw = ((quad.uv[2] - quad.uv[0]) * alpha_w).round() as u32;
                let ah = ((quad.uv[3] - quad.uv[1]) * alpha_h).round() as u32;
                if let Some(region) = scene
                    .atlas
                    .alpha_regions
                    .iter()
                    .find(|r| r.x == ax && r.y == ay && r.width == aw && r.height == ah)
                {
                    let dst_x0 = (quad.rect.x * scale).round() as i32;
                    let dst_y0 = (quad.rect.y * scale).round() as i32;
                    blit_alpha_mask(
                        pixmap.data_mut(),
                        max_w as i32,
                        max_h as i32,
                        pixel_clip,
                        dst_x0,
                        dst_y0,
                        region.width as i32,
                        region.height as i32,
                        &region.data,
                        quad.color,
                    );
                }
            }
            QuadKind::GlyphColor => {
                let cx = (quad.uv[0] * color_w).round() as u32;
                let cy = (quad.uv[1] * color_h).round() as u32;
                let cw = ((quad.uv[2] - quad.uv[0]) * color_w).round() as u32;
                let ch = ((quad.uv[3] - quad.uv[1]) * color_h).round() as u32;
                if let Some(region) = scene
                    .atlas
                    .color_regions
                    .iter()
                    .find(|r| r.x == cx && r.y == cy && r.width == cw && r.height == ch)
                {
                    let dst_x0 = (quad.rect.x * scale).round() as i32;
                    let dst_y0 = (quad.rect.y * scale).round() as i32;
                    blit_color_rgba(
                        pixmap.data_mut(),
                        max_w as i32,
                        max_h as i32,
                        pixel_clip,
                        dst_x0,
                        dst_y0,
                        region.width as i32,
                        region.height as i32,
                        &region.data,
                        quad.color.a,
                    );
                }
            }
            QuadKind::Image => {
                let Some(avatar) = scene.images.get(quad.image_index as usize) else {
                    continue;
                };
                rasterize_image_quad(&mut pixmap, quad, avatar, scale);
            }
        }
    }

    Ok(pixmap_to_frame(&pixmap, scene.size))
}

fn rasterize_image_quad(pixmap: &mut Pixmap, quad: &DrawQuad, avatar: &AvatarBitmap, scale: f32) {
    let expected = avatar
        .width
        .checked_mul(avatar.height)
        .and_then(|p| p.checked_mul(4))
        .map(|b| b as usize);
    if expected != Some(avatar.rgba.len()) || avatar.width == 0 || avatar.height == 0 {
        return;
    }
    let Some(mut src_pm) = Pixmap::new(avatar.width, avatar.height) else {
        return;
    };
    let dst = src_pm.data_mut();
    for (s, d) in avatar
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0)
    {
        let a = u32::from(s[3]);
        d[0] = ((u32::from(s[0]) * a + 127) / 255) as u8;
        d[1] = ((u32::from(s[1]) * a + 127) / 255) as u8;
        d[2] = ((u32::from(s[2]) * a + 127) / 255) as u8;
        d[3] = s[3];
    }

    let dw = quad.rect.w * scale;
    let dh = quad.rect.h * scale;
    if dw <= 0.0 || dh <= 0.0 {
        return;
    }
    let sx = dw / avatar.width as f32;
    let sy = dh / avatar.height as f32;
    let transform =
        Transform::from_scale(sx, sy).post_translate(quad.rect.x * scale, quad.rect.y * scale);
    let opacity = f32::from(quad.color.a) / 255.0;

    let mut mask = if quad.radius > 0.01 {
        mask_rounded_rect(
            pixmap.width(),
            pixmap.height(),
            quad.rect.to_rect_f(),
            quad.radius,
            scale,
        )
    } else {
        None
    };

    if quad.clip.w > 0.0 && quad.clip.h > 0.0 {
        if let Some(clip_path) = rounded_rect_path(
            quad.clip.x * scale,
            quad.clip.y * scale,
            quad.clip.w * scale,
            quad.clip.h * scale,
            quad.clip_radius * scale,
        ) {
            if let Some(ref mut m) = mask {
                m.intersect_path(&clip_path, FillRule::Winding, true, Transform::identity());
            } else if let Some(mut m) = Mask::new(pixmap.width(), pixmap.height()) {
                m.fill_path(&clip_path, FillRule::Winding, true, Transform::identity());
                mask = Some(m);
            }
        }
    }

    if let Some(ref clip_mask) = mask {
        let Some(rect) = Rect::from_xywh(quad.rect.x * scale, quad.rect.y * scale, dw, dh) else {
            return;
        };
        let paint = Paint {
            shader: Pattern::new(
                src_pm.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                opacity,
                transform,
            ),
            anti_alias: true,
            ..Paint::default()
        };
        pixmap.fill_rect(rect, &paint, Transform::identity(), Some(clip_mask));
    } else {
        let paint = PixmapPaint {
            opacity,
            quality: FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };
        pixmap.draw_pixmap(0, 0, src_pm.as_ref(), &paint, transform, None);
    }
}
