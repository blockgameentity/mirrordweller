use std::cell::RefCell;

use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontFamilyName, FontWeight,
    GenericFamily, Layout, LayoutContext, PositionedLayoutItem, StyleProperty,
};
use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::Format;
use swash::FontRef;
use tiny_skia::{
    Color as SkiaColor, FillRule, FilterQuality, LineCap, LineJoin, Mask, Paint, Path, PathBuilder,
    Pattern, Pixmap, PixmapPaint, Rect, SpreadMode, Stroke, Transform,
};

use crate::{AvatarBitmap, Color, OverlaySize, RgbaFrame};

use super::scene::{DrawQuad, GlyphAtlas, GlyphAtlasSnapshot, GlyphKey, SceneRect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VAlign {
    Top,
    Center,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TextStyle {
    pub(super) font_size: f32,
    pub(super) weight: f32,
    pub(super) color: Color,
    pub(super) h_align: HAlign,
    pub(super) v_align: VAlign,
    pub(super) wrap: bool,
    pub(super) max_lines: Option<usize>,
    pub(super) elide: bool,
    pub(super) shadow: Option<Color>,
}

impl TextStyle {
    pub(super) fn regular(font_size: f32, color: Color) -> Self {
        Self {
            font_size,
            weight: 400.0,
            color,
            h_align: HAlign::Left,
            v_align: VAlign::Top,
            wrap: false,
            max_lines: None,
            elide: false,
            shadow: None,
        }
    }

    pub(super) fn semibold(font_size: f32, color: Color) -> Self {
        Self {
            weight: 600.0,
            ..Self::regular(font_size, color)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct RectF {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

impl RectF {
    pub(super) fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub(super) fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PixelClip {
    pub(super) x0: i32,
    pub(super) y0: i32,
    pub(super) x1: i32,
    pub(super) y1: i32,
}

impl PixelClip {
    pub(super) fn from_rect(rect: RectF, scale: f32, max_w: u32, max_h: u32) -> Self {
        let x0 = (rect.x * scale).floor().max(0.0) as i32;
        let y0 = (rect.y * scale).floor().max(0.0) as i32;
        let x1 = ((rect.x + rect.w) * scale).ceil().min(max_w as f32) as i32;
        let y1 = ((rect.y + rect.h) * scale).ceil().min(max_h as f32) as i32;
        Self { x0, y0, x1, y1 }
    }

    pub(super) fn intersect(self, other: Self) -> Self {
        Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }
}

pub(super) struct TextEngine {
    font_cx: FontContext,
    layout_cx: LayoutContext<()>,
    scale_cx: ScaleContext,
    atlas: GlyphAtlas,
}

impl TextEngine {
    fn new() -> Self {
        Self {
            font_cx: FontContext::new(),
            layout_cx: LayoutContext::new(),
            scale_cx: ScaleContext::new(),
            atlas: GlyphAtlas::new(),
        }
    }

    pub(super) fn atlas_generation(&self) -> u64 {
        self.atlas.generation()
    }

    pub(super) fn atlas_snapshot(&self) -> GlyphAtlasSnapshot {
        self.atlas.snapshot()
    }

    pub(super) fn normalize_scene_uvs(&self, quads: &mut [DrawQuad]) {
        let (aw, ah) = self.atlas.alpha_size();
        let (cw, ch) = self.atlas.color_size();
        let inv_aw = 1.0 / aw.max(1) as f32;
        let inv_ah = 1.0 / ah.max(1) as f32;
        let inv_cw = 1.0 / cw.max(1) as f32;
        let inv_ch = 1.0 / ch.max(1) as f32;
        for quad in quads {
            match quad.kind {
                super::scene::QuadKind::GlyphAlpha => {
                    quad.uv[0] *= inv_aw;
                    quad.uv[1] *= inv_ah;
                    quad.uv[2] *= inv_aw;
                    quad.uv[3] *= inv_ah;
                }
                super::scene::QuadKind::GlyphColor => {
                    quad.uv[0] *= inv_cw;
                    quad.uv[1] *= inv_ch;
                    quad.uv[2] *= inv_cw;
                    quad.uv[3] *= inv_ch;
                }
                _ => {}
            }
        }
    }

    fn build_layout(
        &mut self,
        text: &str,
        font_size: f32,
        weight: f32,
        scale: f32,
        max_advance_px: Option<f32>,
        align: Alignment,
    ) -> Layout<()> {
        let mut builder = self
            .layout_cx
            .ranged_builder(&mut self.font_cx, text, scale, true);
        builder.push_default(StyleProperty::FontFamily(FontFamily::Single(
            FontFamilyName::Generic(GenericFamily::SansSerif),
        )));
        builder.push_default(StyleProperty::FontSize(font_size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(weight)));
        let mut layout = builder.build(text);
        // Read while the lines are broken.
        layout.set_alignment(align, AlignmentOptions::default());
        layout.break_all_lines(max_advance_px);
        layout
    }

    pub(super) fn measure_single_line(
        &mut self,
        text: &str,
        font_size: f32,
        weight: f32,
        scale: f32,
    ) -> (f32, f32) {
        if text.is_empty() {
            let probe = self.build_layout("Ay", font_size, weight, scale, None, Alignment::Start);
            return (0.0, probe.height() / scale);
        }
        let layout = self.build_layout(text, font_size, weight, scale, None, Alignment::Start);
        (layout.full_width() / scale, layout.height() / scale)
    }

    /// How far below its top the first line stands, which each script's font decides for itself.
    /// `max_width` wraps the text.
    pub(super) fn first_baseline(
        &mut self,
        text: &str,
        font_size: f32,
        weight: f32,
        max_width: Option<f32>,
        scale: f32,
    ) -> f32 {
        let max_px = max_width.map(|width| (width * scale).max(1.0));
        let layout = self.build_layout(text, font_size, weight, scale, max_px, Alignment::Start);
        let baseline = layout.lines().next().map(|line| line.metrics().baseline);
        baseline.unwrap_or(0.0) / scale
    }

    pub(super) fn measure_wrapped(
        &mut self,
        text: &str,
        font_size: f32,
        weight: f32,
        max_width: f32,
        scale: f32,
    ) -> (f32, f32, usize) {
        if text.is_empty() {
            let probe = self.build_layout("Ay", font_size, weight, scale, None, Alignment::Start);
            return (0.0, probe.height() / scale, 0);
        }
        let max_px = (max_width.max(1.0) * scale).max(1.0);
        let layout = self.build_layout(
            text,
            font_size,
            weight,
            scale,
            Some(max_px),
            Alignment::Start,
        );
        (
            layout.full_width() / scale,
            layout.height() / scale,
            layout.len(),
        )
    }

    pub(super) fn measure_wrapped_clamped(
        &mut self,
        text: &str,
        font_size: f32,
        weight: f32,
        max_width: f32,
        max_lines: usize,
        scale: f32,
    ) -> (f32, bool) {
        if text.is_empty() {
            return (0.0, false);
        }
        let max_px = (max_width.max(1.0) * scale).max(1.0);
        let layout = self.build_layout(
            text,
            font_size,
            weight,
            scale,
            Some(max_px),
            Alignment::Start,
        );
        let truncated = layout.len() > max_lines;
        let height_px = layout
            .lines()
            .take(max_lines)
            .map(|line| line.metrics().line_height)
            .sum::<f32>();
        (height_px / scale, truncated)
    }

    fn elide_single_line(
        &mut self,
        text: &str,
        font_size: f32,
        weight: f32,
        max_width: f32,
        scale: f32,
    ) -> String {
        let (full_w, _) = self.measure_single_line(text, font_size, weight, scale);
        if full_w <= max_width + 0.25 {
            return text.to_string();
        }
        let (ell_w, _) = self.measure_single_line("…", font_size, weight, scale);
        if ell_w >= max_width {
            return "…".to_string();
        }
        let mut boundaries: Vec<usize> = text.char_indices().map(|(idx, _)| idx).collect();
        boundaries.push(text.len());
        let mut low = 0usize;
        let mut high = boundaries.len().saturating_sub(1);
        let mut best = 0usize;
        while low <= high {
            let mid = (low + high) / 2;
            let end = boundaries[mid];
            let candidate = format!("{}…", text[..end].trim_end());
            let (w, _) = self.measure_single_line(&candidate, font_size, weight, scale);
            if w <= max_width {
                best = mid;
                low = mid + 1;
            } else if mid == 0 {
                break;
            } else {
                high = mid - 1;
            }
        }
        let end = boundaries[best];
        format!("{}…", text[..end].trim_end())
    }

    pub(super) fn draw_text(
        &mut self,
        pixmap: &mut Pixmap,
        text: &str,
        rect: RectF,
        style: TextStyle,
        scale: f32,
        clip: Option<PixelClip>,
    ) {
        if text.is_empty() || rect.w <= 0.0 || rect.h <= 0.0 || style.color.a == 0 {
            return;
        }
        let owned;
        let display_text = if !style.wrap && style.elide {
            owned = self.elide_single_line(text, style.font_size, style.weight, rect.w, scale);
            owned.as_str()
        } else {
            text
        };

        let parley_align = match style.h_align {
            HAlign::Left => Alignment::Start,
            HAlign::Center => Alignment::Center,
            HAlign::Right => Alignment::End,
        };
        let max_advance_px = if style.wrap || style.h_align != HAlign::Left {
            Some((rect.w * scale).max(1.0))
        } else {
            None
        };
        let mut layout = self.build_layout(
            display_text,
            style.font_size,
            style.weight,
            scale,
            max_advance_px,
            parley_align,
        );
        if !style.wrap && style.h_align != HAlign::Left && layout.len() > 1 {
            // Re-layout single-line centered/right text without wrapping, then align manually.
            layout = self.build_layout(
                display_text,
                style.font_size,
                style.weight,
                scale,
                None,
                Alignment::Start,
            );
        }

        let line_limit = style.max_lines.unwrap_or(usize::MAX);
        let shown_height_px: f32 = layout
            .lines()
            .take(line_limit)
            .map(|line| line.metrics().line_height)
            .sum();

        let origin_x_px = if !style.wrap && max_advance_px.is_none()
            || (!style.wrap
                && layout.len() == 1
                && style.h_align != HAlign::Left
                && layout.layout_max_advance().is_infinite())
        {
            let text_w_px = layout.full_width();
            match style.h_align {
                HAlign::Left => rect.x * scale,
                HAlign::Center => rect.x * scale + (rect.w * scale - text_w_px) * 0.5,
                HAlign::Right => (rect.x + rect.w) * scale - text_w_px,
            }
        } else {
            rect.x * scale
        };

        let origin_y_px = match style.v_align {
            VAlign::Top => rect.y * scale,
            VAlign::Center => rect.y * scale + (rect.h * scale - shown_height_px) * 0.5,
        };

        let base_clip = PixelClip {
            x0: 0,
            y0: 0,
            x1: pixmap.width() as i32,
            y1: pixmap.height() as i32,
        };
        let effective_clip = clip.map_or(base_clip, |c| base_clip.intersect(c));

        if let Some(shadow_color) = style.shadow {
            self.rasterize_layout(
                pixmap,
                &layout,
                line_limit,
                origin_x_px + scale,
                origin_y_px + scale,
                shadow_color,
                effective_clip,
            );
        }
        self.rasterize_layout(
            pixmap,
            &layout,
            line_limit,
            origin_x_px,
            origin_y_px,
            style.color,
            effective_clip,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn rasterize_layout(
        &mut self,
        pixmap: &mut Pixmap,
        layout: &Layout<()>,
        line_limit: usize,
        origin_x: f32,
        origin_y: f32,
        color: Color,
        clip: PixelClip,
    ) {
        if color.a == 0 {
            return;
        }
        let pm_width = pixmap.width() as i32;
        let pm_height = pixmap.height() as i32;
        let data = pixmap.data_mut();

        for line in layout.lines().take(line_limit) {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                    continue;
                };
                let run = glyph_run.run();
                let font = run.font();
                let Some(font_ref) = FontRef::from_index(font.data.as_ref(), font.index as usize)
                else {
                    continue;
                };
                let font_size = run.font_size();
                let coords = run.normalized_coords();
                let mut scaler = self
                    .scale_cx
                    .builder(font_ref)
                    .size(font_size)
                    .hint(true)
                    .normalized_coords(coords.iter().map(|coord| coord.to_bits()))
                    .build();

                let mut pen_x = origin_x + glyph_run.offset();
                let baseline_y = origin_y + glyph_run.baseline();

                for glyph in glyph_run.glyphs() {
                    let gx = pen_x + glyph.x;
                    let gy = baseline_y - glyph.y;
                    pen_x += glyph.advance;

                    let render_img = Render::new(&[
                        Source::ColorOutline(0),
                        Source::ColorBitmap(StrikeWith::BestFit),
                        Source::Outline,
                    ])
                    .format(Format::Alpha)
                    .render(&mut scaler, glyph.id as u16);

                    let Some(image) = render_img else {
                        continue;
                    };
                    let gw = image.placement.width as i32;
                    let gh = image.placement.height as i32;
                    if gw <= 0 || gh <= 0 {
                        continue;
                    }
                    let dst_x0 = gx.round() as i32 + image.placement.left;
                    let dst_y0 = gy.round() as i32 - image.placement.top;

                    match image.content {
                        Content::Mask => {
                            blit_alpha_mask(
                                data,
                                pm_width,
                                pm_height,
                                clip,
                                dst_x0,
                                dst_y0,
                                gw,
                                gh,
                                &image.data,
                                color,
                            );
                        }
                        Content::Color => {
                            blit_color_rgba(
                                data,
                                pm_width,
                                pm_height,
                                clip,
                                dst_x0,
                                dst_y0,
                                gw,
                                gh,
                                &image.data,
                                color.a,
                            );
                        }
                        Content::SubpixelMask => {
                            // Fallback: average RGB subpixel coverage.
                            let mut alpha_buf = Vec::with_capacity((gw * gh) as usize);
                            for chunk in image.data.as_chunks::<4>().0 {
                                let avg = ((u16::from(chunk[0])
                                    + u16::from(chunk[1])
                                    + u16::from(chunk[2]))
                                    / 3) as u8;
                                alpha_buf.push(avg);
                            }
                            blit_alpha_mask(
                                data, pm_width, pm_height, clip, dst_x0, dst_y0, gw, gh,
                                &alpha_buf, color,
                            );
                        }
                    }
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_text_quads(
        &mut self,
        out: &mut Vec<DrawQuad>,
        text: &str,
        rect: RectF,
        style: TextStyle,
        scale: f32,
        clip: SceneRect,
        clip_radius: f32,
    ) {
        if text.is_empty() || rect.w <= 0.0 || rect.h <= 0.0 || style.color.a == 0 {
            return;
        }
        let owned;
        let display_text = if !style.wrap && style.elide {
            owned = self.elide_single_line(text, style.font_size, style.weight, rect.w, scale);
            owned.as_str()
        } else {
            text
        };

        let (layout, line_limit, origin_x_px, origin_y_px) =
            self.layout_text_positioned(display_text, rect, style, scale);

        if let Some(shadow_color) = style.shadow {
            self.emit_layout_quads(
                out,
                &layout,
                line_limit,
                origin_x_px + scale,
                origin_y_px + scale,
                scale,
                shadow_color,
                clip,
                clip_radius,
            );
        }
        self.emit_layout_quads(
            out,
            &layout,
            line_limit,
            origin_x_px,
            origin_y_px,
            scale,
            style.color,
            clip,
            clip_radius,
        );
    }

    fn layout_text_positioned(
        &mut self,
        display_text: &str,
        rect: RectF,
        style: TextStyle,
        scale: f32,
    ) -> (Layout<()>, usize, f32, f32) {
        let parley_align = match style.h_align {
            HAlign::Left => Alignment::Start,
            HAlign::Center => Alignment::Center,
            HAlign::Right => Alignment::End,
        };
        let max_advance_px = if style.wrap || style.h_align != HAlign::Left {
            Some((rect.w * scale).max(1.0))
        } else {
            None
        };
        let mut layout = self.build_layout(
            display_text,
            style.font_size,
            style.weight,
            scale,
            max_advance_px,
            parley_align,
        );
        if !style.wrap && style.h_align != HAlign::Left && layout.len() > 1 {
            layout = self.build_layout(
                display_text,
                style.font_size,
                style.weight,
                scale,
                None,
                Alignment::Start,
            );
        }

        let line_limit = style.max_lines.unwrap_or(usize::MAX);
        let shown_height_px: f32 = layout
            .lines()
            .take(line_limit)
            .map(|line| line.metrics().line_height)
            .sum();

        let origin_x_px = if !style.wrap
            && (max_advance_px.is_none()
                || (layout.len() == 1
                    && style.h_align != HAlign::Left
                    && layout.layout_max_advance().is_infinite()))
        {
            let text_w_px = layout.full_width();
            match style.h_align {
                HAlign::Left => rect.x * scale,
                HAlign::Center => rect.x * scale + (rect.w * scale - text_w_px) * 0.5,
                HAlign::Right => (rect.x + rect.w) * scale - text_w_px,
            }
        } else {
            rect.x * scale
        };

        let origin_y_px = match style.v_align {
            VAlign::Top => rect.y * scale,
            VAlign::Center => rect.y * scale + (rect.h * scale - shown_height_px) * 0.5,
        };

        (layout, line_limit, origin_x_px, origin_y_px)
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_layout_quads(
        &mut self,
        out: &mut Vec<DrawQuad>,
        layout: &Layout<()>,
        line_limit: usize,
        origin_x: f32,
        origin_y: f32,
        scale: f32,
        color: Color,
        clip: SceneRect,
        clip_radius: f32,
    ) {
        if color.a == 0 {
            return;
        }
        let inv_scale = 1.0 / scale.max(1e-4);

        for line in layout.lines().take(line_limit) {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                    continue;
                };
                let run = glyph_run.run();
                let font = run.font();
                let font_id = font.data.id();
                let font_index = font.index;
                let font_size = run.font_size();
                let coords = run.normalized_coords();
                let Some(font_ref) = FontRef::from_index(font.data.as_ref(), font.index as usize)
                else {
                    continue;
                };

                let mut pen_x = origin_x + glyph_run.offset();
                let baseline_y = origin_y + glyph_run.baseline();

                for glyph in glyph_run.glyphs() {
                    let gx = pen_x + glyph.x;
                    let gy = baseline_y - glyph.y;
                    pen_x += glyph.advance;

                    let key = GlyphKey::new(
                        font_id,
                        font_index,
                        font_size,
                        glyph.id as u16,
                        coords.iter().map(|c| c.to_bits()),
                    );
                    let entry = match self.atlas.get(&key) {
                        Some(entry) => entry,
                        None => {
                            let mut scaler = self
                                .scale_cx
                                .builder(font_ref)
                                .size(font_size)
                                .hint(true)
                                .normalized_coords(coords.iter().map(|c| c.to_bits()))
                                .build();
                            let Some(image) = Render::new(&[
                                Source::ColorOutline(0),
                                Source::ColorBitmap(StrikeWith::BestFit),
                                Source::Outline,
                            ])
                            .format(Format::Alpha)
                            .render(&mut scaler, glyph.id as u16) else {
                                continue;
                            };
                            let gw = image.placement.width;
                            let gh = image.placement.height;
                            if gw == 0 || gh == 0 {
                                continue;
                            }
                            let inserted = match image.content {
                                Content::Mask => self.atlas.insert_alpha(
                                    key,
                                    gw,
                                    gh,
                                    image.placement.left,
                                    image.placement.top,
                                    image.data,
                                ),
                                Content::Color => self.atlas.insert_color(
                                    key,
                                    gw,
                                    gh,
                                    image.placement.left,
                                    image.placement.top,
                                    image.data,
                                ),
                                Content::SubpixelMask => {
                                    let mut alpha_buf = Vec::with_capacity((gw * gh) as usize);
                                    for chunk in image.data.as_chunks::<4>().0 {
                                        let avg = ((u16::from(chunk[0])
                                            + u16::from(chunk[1])
                                            + u16::from(chunk[2]))
                                            / 3)
                                            as u8;
                                        alpha_buf.push(avg);
                                    }
                                    self.atlas.insert_alpha(
                                        key,
                                        gw,
                                        gh,
                                        image.placement.left,
                                        image.placement.top,
                                        alpha_buf,
                                    )
                                }
                            };
                            let Some(entry) = inserted else {
                                continue;
                            };
                            entry
                        }
                    };

                    let dst_x0 = (gx.round() + entry.left as f32) * inv_scale;
                    let dst_y0 = (gy.round() - entry.top as f32) * inv_scale;
                    let dst_w = entry.width as f32 * inv_scale;
                    let dst_h = entry.height as f32 * inv_scale;
                    // Store pixel-space rect in UV; normalize_scene_uvs divides by final atlas size.
                    let raw_uv = [
                        entry.x as f32,
                        entry.y as f32,
                        (entry.x + entry.width) as f32,
                        (entry.y + entry.height) as f32,
                    ];
                    let quad = if entry.is_color {
                        DrawQuad::glyph_color(
                            SceneRect::new(dst_x0, dst_y0, dst_w, dst_h),
                            raw_uv,
                            color.a,
                            clip,
                            clip_radius,
                        )
                    } else {
                        DrawQuad::glyph_alpha(
                            SceneRect::new(dst_x0, dst_y0, dst_w, dst_h),
                            raw_uv,
                            color,
                            clip,
                            clip_radius,
                        )
                    };
                    out.push(quad);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn blit_alpha_mask(
    dst: &mut [u8],
    dst_w: i32,
    dst_h: i32,
    clip: PixelClip,
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    mask: &[u8],
    color: Color,
) {
    let min_x = x0.max(clip.x0).max(0);
    let min_y = y0.max(clip.y0).max(0);
    let max_x = (x0 + w).min(clip.x1).min(dst_w);
    let max_y = (y0 + h).min(clip.y1).min(dst_h);
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let ca = u32::from(color.a);
    let cr = u32::from(color.r);
    let cg = u32::from(color.g);
    let cb = u32::from(color.b);

    for py in min_y..max_y {
        let sy = (py - y0) as usize;
        let row_src = sy * w as usize;
        let row_dst = (py as usize * dst_w as usize) * 4;
        for px in min_x..max_x {
            let cov = u32::from(mask[row_src + (px - x0) as usize]);
            if cov == 0 {
                continue;
            }
            let sa = (ca * cov + 127) / 255;
            if sa == 0 {
                continue;
            }
            let sr = (cr * sa + 127) / 255;
            let sg = (cg * sa + 127) / 255;
            let sb = (cb * sa + 127) / 255;

            let idx = row_dst + px as usize * 4;
            let inv = 255 - sa;
            dst[idx] = (sr + (u32::from(dst[idx]) * inv + 127) / 255).min(255) as u8;
            dst[idx + 1] = (sg + (u32::from(dst[idx + 1]) * inv + 127) / 255).min(255) as u8;
            dst[idx + 2] = (sb + (u32::from(dst[idx + 2]) * inv + 127) / 255).min(255) as u8;
            dst[idx + 3] = (sa + (u32::from(dst[idx + 3]) * inv + 127) / 255).min(255) as u8;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn blit_color_rgba(
    dst: &mut [u8],
    dst_w: i32,
    dst_h: i32,
    clip: PixelClip,
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    src: &[u8],
    opacity: u8,
) {
    let min_x = x0.max(clip.x0).max(0);
    let min_y = y0.max(clip.y0).max(0);
    let max_x = (x0 + w).min(clip.x1).min(dst_w);
    let max_y = (y0 + h).min(clip.y1).min(dst_h);
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let op = u32::from(opacity);
    for py in min_y..max_y {
        let sy = (py - y0) as usize;
        let row_src = sy * w as usize * 4;
        let row_dst = (py as usize * dst_w as usize) * 4;
        for px in min_x..max_x {
            let s_idx = row_src + (px - x0) as usize * 4;
            let sa = (u32::from(src[s_idx + 3]) * op + 127) / 255;
            if sa == 0 {
                continue;
            }
            let sr = (u32::from(src[s_idx]) * sa + 127) / 255;
            let sg = (u32::from(src[s_idx + 1]) * sa + 127) / 255;
            let sb = (u32::from(src[s_idx + 2]) * sa + 127) / 255;

            let idx = row_dst + px as usize * 4;
            let inv = 255 - sa;
            dst[idx] = (sr + (u32::from(dst[idx]) * inv + 127) / 255).min(255) as u8;
            dst[idx + 1] = (sg + (u32::from(dst[idx + 1]) * inv + 127) / 255).min(255) as u8;
            dst[idx + 2] = (sb + (u32::from(dst[idx + 2]) * inv + 127) / 255).min(255) as u8;
            dst[idx + 3] = (sa + (u32::from(dst[idx + 3]) * inv + 127) / 255).min(255) as u8;
        }
    }
}

thread_local! {
    static TEXT_ENGINE: RefCell<TextEngine> = RefCell::new(TextEngine::new());
}

pub(super) fn with_text_engine<R>(f: impl FnOnce(&mut TextEngine) -> R) -> R {
    TEXT_ENGINE.with(|cell| f(&mut cell.borrow_mut()))
}

pub(super) fn color_with_opacity(color: Color, opacity: f32) -> Color {
    let a = (f32::from(color.a) * opacity.clamp(0.0, 1.0)).round() as u8;
    Color::rgba(color.r, color.g, color.b, a)
}

pub(super) fn skia_paint(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(SkiaColor::from_rgba8(color.r, color.g, color.b, color.a));
    paint.anti_alias = true;
    paint
}

pub(super) fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    if r <= 0.01 {
        let rect = Rect::from_xywh(x, y, w, h)?;
        return Some(PathBuilder::from_rect(rect));
    }
    // Cubic Bezier approximation of a 90-degree circular arc.
    const K: f32 = 0.5522848;
    let c = r * K;
    let x1 = x + w;
    let y1 = y + h;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x1 - r, y);
    pb.cubic_to(x1 - r + c, y, x1, y + r - c, x1, y + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + c, x1 - r + c, y1, x1 - r, y1);
    pb.line_to(x + r, y1);
    pb.cubic_to(x + r - c, y1, x, y1 - r + c, x, y1 - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - c, x + r - c, y, x + r, y);
    pb.close();
    pb.finish()
}

pub(super) fn fill_rounded_rect(
    pixmap: &mut Pixmap,
    rect: RectF,
    radius: f32,
    color: Color,
    scale: f32,
    mask: Option<&Mask>,
) {
    if color.a == 0 || rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let Some(path) = rounded_rect_path(
        rect.x * scale,
        rect.y * scale,
        rect.w * scale,
        rect.h * scale,
        radius * scale,
    ) else {
        return;
    };
    let paint = skia_paint(color);
    pixmap.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        mask,
    );
}

pub(super) fn stroke_rounded_rect_inset(
    pixmap: &mut Pixmap,
    rect: RectF,
    radius: f32,
    border_width: f32,
    color: Color,
    scale: f32,
    mask: Option<&Mask>,
) {
    if color.a == 0 || border_width <= 0.0 || rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let sw = border_width * scale;
    let half = sw * 0.5;
    let x = rect.x * scale + half;
    let y = rect.y * scale + half;
    let w = (rect.w * scale - sw).max(0.0);
    let h = (rect.h * scale - sw).max(0.0);
    let r = (radius * scale - half).max(0.0);
    let Some(path) = rounded_rect_path(x, y, w, h, r) else {
        return;
    };
    let paint = skia_paint(color);
    let stroke = Stroke {
        width: sw,
        ..Stroke::default()
    };
    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), mask);
}

pub(super) fn mask_rounded_rect(
    width: u32,
    height: u32,
    rect: RectF,
    radius: f32,
    scale: f32,
) -> Option<Mask> {
    let mut mask = Mask::new(width, height)?;
    let path = rounded_rect_path(
        rect.x * scale,
        rect.y * scale,
        rect.w * scale,
        rect.h * scale,
        radius * scale,
    )?;
    mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
    Some(mask)
}

pub(super) fn draw_avatar_placeholder(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    diameter: f32,
    scale: f32,
    opacity: f32,
) {
    let radius = diameter * 0.5;
    let bg = color_with_opacity(Color::rgba(0x2a, 0x34, 0x41, 255), opacity);
    let line = color_with_opacity(Color::rgba(0x9a, 0xa8, 0xba, 255), opacity);
    let stroke_w = diameter * 0.075;

    fill_rounded_rect(
        pixmap,
        RectF::new(x, y, diameter, diameter),
        radius,
        bg,
        scale,
        None,
    );
    let Some(circle_mask) = mask_rounded_rect(
        pixmap.width(),
        pixmap.height(),
        RectF::new(x, y, diameter, diameter),
        radius,
        scale,
    ) else {
        return;
    };

    // Head outline
    let head_d = diameter * 0.4167;
    stroke_rounded_rect_inset(
        pixmap,
        RectF::new(x + diameter * 0.2917, y + diameter * 0.125, head_d, head_d),
        head_d * 0.5,
        stroke_w,
        line,
        scale,
        Some(&circle_mask),
    );

    // Shoulders clipped to top 87.5% of avatar circle
    let mut shoulder_mask = circle_mask;
    if let Some(clip_path) = rounded_rect_path(
        x * scale,
        y * scale,
        diameter * scale,
        diameter * 0.875 * scale,
        0.0,
    ) {
        shoulder_mask.intersect_path(&clip_path, FillRule::Winding, false, Transform::identity());
    }
    let body_d = diameter * 0.6667;
    stroke_rounded_rect_inset(
        pixmap,
        RectF::new(x + diameter * 0.1667, y + diameter * 0.5417, body_d, body_d),
        body_d * 0.5,
        stroke_w,
        line,
        scale,
        Some(&shoulder_mask),
    );
}

pub(super) fn push_avatar_placeholder_quads(
    out: &mut Vec<DrawQuad>,
    x: f32,
    y: f32,
    diameter: f32,
    opacity: f32,
) {
    let radius = diameter * 0.5;
    let bg = color_with_opacity(Color::rgba(0x2a, 0x34, 0x41, 255), opacity);
    let line = color_with_opacity(Color::rgba(0x9a, 0xa8, 0xba, 255), opacity);
    let stroke_w = diameter * 0.075;
    let circle_clip = SceneRect::new(x, y, diameter, diameter);

    out.push(DrawQuad::rounded_rect(
        circle_clip,
        radius,
        bg,
        SceneRect::empty(),
        0.0,
    ));

    // Head outline
    let head_d = diameter * 0.4167;
    out.push(DrawQuad::rounded_rect_stroke(
        SceneRect::new(x + diameter * 0.2917, y + diameter * 0.125, head_d, head_d),
        head_d * 0.5,
        stroke_w,
        line,
        circle_clip,
        radius,
    ));

    // Shoulders clipped to top 87.5% of avatar circle
    let shoulder_clip = SceneRect::new(x, y, diameter, diameter * 0.875);
    let body_d = diameter * 0.6667;
    out.push(DrawQuad::rounded_rect_stroke(
        SceneRect::new(x + diameter * 0.1667, y + diameter * 0.5417, body_d, body_d),
        body_d * 0.5,
        stroke_w,
        line,
        shoulder_clip,
        radius,
    ));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_avatar_bitmap(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    size: f32,
    avatar: &AvatarBitmap,
    scale: f32,
    opacity: f32,
    clip_circle: bool,
) -> bool {
    let expected = avatar
        .width
        .checked_mul(avatar.height)
        .and_then(|p| p.checked_mul(4))
        .map(|b| b as usize);
    if expected != Some(avatar.rgba.len()) || avatar.width == 0 || avatar.height == 0 {
        return false;
    }
    let Some(mut src_pm) = Pixmap::new(avatar.width, avatar.height) else {
        return false;
    };
    // Convert straight RGBA to premultiplied RGBA for tiny-skia.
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

    let dst_size_px = size * scale;
    let sx = dst_size_px / avatar.width as f32;
    let sy = dst_size_px / avatar.height as f32;
    let transform = Transform::from_scale(sx, sy).post_translate(x * scale, y * scale);
    let mask = if clip_circle {
        mask_rounded_rect(
            pixmap.width(),
            pixmap.height(),
            RectF::new(x, y, size, size),
            size * 0.5,
            scale,
        )
    } else {
        None
    };

    if let Some(ref clip_mask) = mask {
        let Some(rect) = Rect::from_xywh(x * scale, y * scale, dst_size_px, dst_size_px) else {
            return false;
        };
        let paint = Paint {
            shader: Pattern::new(
                src_pm.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                opacity.clamp(0.0, 1.0),
                transform,
            ),
            anti_alias: true,
            ..Paint::default()
        };
        pixmap.fill_rect(rect, &paint, Transform::identity(), Some(clip_mask));
    } else {
        let paint = PixmapPaint {
            opacity: opacity.clamp(0.0, 1.0),
            quality: FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };
        pixmap.draw_pixmap(0, 0, src_pm.as_ref(), &paint, transform, None);
    }
    true
}

pub(super) fn draw_favorite_star(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    size: f32,
    color: Color,
    scale: f32,
) {
    // 5-point star in a 24x24 viewBox.
    const PTS: [(f32, f32); 10] = [
        (12.0, 2.0),
        (15.09, 8.26),
        (22.0, 9.27),
        (17.0, 14.14),
        (18.18, 21.0),
        (12.0, 17.77),
        (5.82, 21.0),
        (7.0, 14.14),
        (2.0, 9.27),
        (8.91, 8.26),
    ];
    let s = (size * scale) / 24.0;
    let ox = x * scale;
    let oy = y * scale;
    let mut pb = PathBuilder::new();
    pb.move_to(ox + PTS[0].0 * s, oy + PTS[0].1 * s);
    for &(px, py) in &PTS[1..] {
        pb.line_to(ox + px * s, oy + py * s);
    }
    pb.close();
    let Some(path) = pb.finish() else {
        return;
    };
    let paint = skia_paint(color);
    pixmap.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    let stroke = Stroke {
        width: 2.5 * s,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

pub(super) fn pixmap_to_frame(pixmap: &Pixmap, size: OverlaySize) -> RgbaFrame {
    RgbaFrame::new(size, pixmap.data().to_vec())
}

pub(super) fn new_pixmap(size: OverlaySize) -> Result<Pixmap, String> {
    if size.width == 0 || size.height == 0 {
        return Err(format!("invalid panel size {}x{}", size.width, size.height));
    }
    Pixmap::new(size.width, size.height)
        .ok_or_else(|| format!("invalid panel size {}x{}", size.width, size.height))
}
