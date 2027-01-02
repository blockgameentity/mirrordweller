use std::collections::HashMap;
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;

use crate::{Color, DesktopWidgetAction, DesktopWidgetRow, DesktopWidgetSurfaceModel};

use super::canvas::{
    color_with_opacity, draw_avatar_bitmap, draw_avatar_placeholder, fill_rounded_rect,
    stroke_rounded_rect_inset, with_text_engine, PixelClip, RectF, TextStyle,
};

const BG_BASE_R: u8 = 0x12;
const BG_BASE_G: u8 = 0x14;
const BG_BASE_B: u8 = 0x1a;
const FRAME_BORDER_COLOR: Color = Color::rgba(0xff, 0xff, 0xff, 0x2e);
const SHADOW_COLOR: Color = Color::rgba(0x00, 0x00, 0x00, 0xc8);

const ACTOR_NORMAL: Color = Color::rgba(0xf2, 0xf4, 0xf7, 0xf2);
const ACTOR_WARNING: Color = Color::rgba(0xe7, 0xa3, 0xa3, 0xff);
const DETAIL_NORMAL: Color = Color::rgba(0xe6, 0xea, 0xf0, 0xc0);
const DETAIL_WARNING: Color = Color::rgba(0xd9, 0x8e, 0x8e, 0xe6);
const TIME_COLOR: Color = Color::rgba(0xe6, 0xea, 0xf0, 0x80);
const STAR_COLOR: Color = Color::rgba(0xe1, 0xbe, 0x7d, 0xe6);

const OPACITY_ANIM_DURATION: Duration = Duration::from_millis(300);
const SLIDE_ANIM_DURATION: Duration = Duration::from_millis(250);
const DRAG_THRESHOLD_LOGICAL: f32 = 4.0;
/// The avatar's place in its row.
const AVATAR_TOP: f32 = 3.0;
const AVATAR_SIZE: f32 = 16.0;
/// Where the text of a row stands: capitals and CJK characters reach about 0.72 of the font size
/// above it, so their middle is the avatar's.
const ROW_BASELINE: f32 = AVATAR_TOP + AVATAR_SIZE * 0.5 + 12.0 * 0.36;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HitTarget {
    Actor(u64),
    Detail(u64),
}

#[derive(Clone, Copy, Debug)]
struct ActivePress {
    target: HitTarget,
    start_x: f32,
    start_y: f32,
    drag_started: bool,
}

struct RowLayout {
    id: u64,
    row_rect: RectF,
    avatar_rect: Option<RectF>,
    actor_rect: Option<RectF>,
    star_rect: Option<RectF>,
    detail_rect: RectF,
    detail_hit_rect: RectF,
    time_rect: RectF,
}

pub struct DesktopWidgetHost {
    width: u32,
    height: u32,
    scale: f32,
    rows: Vec<DesktopWidgetRow>,
    entered_at: HashMap<u64, Instant>,
    background_opacity: u8,
    interactive: bool,
    show_frame: bool,
    newest_on_top: bool,
    dirty: bool,
    layouts: Vec<RowLayout>,
    active_press: Option<ActivePress>,
    actions: Vec<DesktopWidgetAction>,
}

impl DesktopWidgetHost {
    pub fn new(width: u32, height: u32, scale: f32) -> Result<Self, String> {
        let scale = if scale > 0.0 { scale } else { 1.0 };
        Ok(Self {
            width: width.max(1),
            height: height.max(1),
            scale,
            rows: Vec::new(),
            entered_at: HashMap::new(),
            background_opacity: 0,
            interactive: false,
            show_frame: false,
            newest_on_top: true,
            dirty: true,
            layouts: Vec::new(),
            active_press: None,
            actions: Vec::new(),
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if (width, height) == (self.width, self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        self.dirty = true;
        self.recompute_layout();
    }

    pub fn set_scale_factor(&mut self, scale: f32) {
        if scale <= 0.0 || (scale - self.scale).abs() < f32::EPSILON {
            return;
        }
        self.scale = scale;
        self.dirty = true;
        self.recompute_layout();
    }

    pub fn write_model(&mut self, model: &DesktopWidgetSurfaceModel) {
        self.background_opacity = model.background_opacity.min(100);
        self.interactive = model.interactive;
        self.show_frame = model.interactive && model.hovered;
        self.newest_on_top = model.newest_on_top;

        let ordered: Vec<DesktopWidgetRow> = if model.newest_on_top {
            model.rows.iter().rev().cloned().collect()
        } else {
            model.rows.clone()
        };

        self.entered_at
            .retain(|id, _| ordered.iter().any(|row| row.id == *id));
        self.rows = ordered;
        self.dirty = true;
        self.recompute_layout();
        // After the layout, whose time would otherwise come off the animation.
        let now = Instant::now();
        for row in &self.rows {
            self.entered_at.entry(row.id).or_insert(now);
        }
    }

    pub fn render_bgra(&mut self, out: &mut [u8]) -> bool {
        let now = Instant::now();
        let animating = self.is_animating_at(now);
        if !self.dirty && !animating {
            return false;
        }
        // A frame drawn mid-animation is followed by one with every row in its place.
        self.dirty = animating;

        let Some(mut pixmap) = Pixmap::new(self.width, self.height) else {
            return false;
        };

        let logical_w = self.width as f32 / self.scale;
        let logical_h = self.height as f32 / self.scale;
        let panel_rect = RectF::new(0.0, 0.0, logical_w, logical_h);

        // Background fill
        let bg_alpha = if self.background_opacity > 0 {
            ((f32::from(self.background_opacity) / 100.0) * 255.0).round() as u8
        } else if self.interactive {
            1
        } else {
            0
        };
        if bg_alpha > 0 {
            fill_rounded_rect(
                &mut pixmap,
                panel_rect,
                10.0,
                Color::rgba(BG_BASE_R, BG_BASE_G, BG_BASE_B, bg_alpha),
                self.scale,
                None,
            );
        }

        // Hover frame border
        if self.show_frame {
            stroke_rounded_rect_inset(
                &mut pixmap,
                panel_rect,
                10.0,
                1.0,
                FRAME_BORDER_COLOR,
                self.scale,
                None,
            );
        }

        let window_clip = PixelClip {
            x0: 0,
            y0: 0,
            x1: self.width as i32,
            y1: self.height as i32,
        };

        for (row, layout) in self.rows.iter().zip(self.layouts.iter()) {
            let elapsed = self
                .entered_at
                .get(&row.id)
                .map_or(OPACITY_ANIM_DURATION, |start| {
                    now.saturating_duration_since(*start)
                });

            let op_t =
                (elapsed.as_secs_f32() / OPACITY_ANIM_DURATION.as_secs_f32()).clamp(0.0, 1.0);
            let opacity = ease_out(op_t);

            let slide_t =
                (elapsed.as_secs_f32() / SLIDE_ANIM_DURATION.as_secs_f32()).clamp(0.0, 1.0);
            let slide_rem = 1.0 - ease_out(slide_t);
            let y_offset = if self.newest_on_top {
                -4.0 * slide_rem
            } else {
                4.0 * slide_rem
            };

            let shifted_top = layout.row_rect.y + y_offset;
            if shifted_top + layout.row_rect.h < 0.0 || shifted_top > logical_h {
                continue;
            }
            if opacity <= 0.001 {
                continue;
            }

            let actor_color = color_with_opacity(
                if row.warning {
                    ACTOR_WARNING
                } else {
                    ACTOR_NORMAL
                },
                opacity,
            );
            let detail_color = color_with_opacity(
                if row.warning {
                    DETAIL_WARNING
                } else {
                    DETAIL_NORMAL
                },
                opacity,
            );
            let time_color = color_with_opacity(TIME_COLOR, opacity);
            let shadow = Some(color_with_opacity(SHADOW_COLOR, opacity));

            if let Some(av) = layout.avatar_rect {
                let av_y = av.y + y_offset;
                let drew_avatar = row.avatar.as_ref().is_some_and(|bitmap| {
                    draw_avatar_bitmap(
                        &mut pixmap,
                        av.x,
                        av_y,
                        av.w,
                        bitmap,
                        self.scale,
                        opacity,
                        true,
                    )
                });
                if !drew_avatar {
                    draw_avatar_placeholder(&mut pixmap, av.x, av_y, av.w, self.scale, opacity);
                }
            }

            with_text_engine(|text| {
                if let Some(actor_rect) = layout.actor_rect {
                    let r = RectF::new(
                        actor_rect.x,
                        actor_rect.y + y_offset,
                        actor_rect.w,
                        actor_rect.h,
                    );
                    let mut style = TextStyle::semibold(12.0, actor_color);
                    style.shadow = shadow;
                    text.draw_text(
                        &mut pixmap,
                        &row.actor,
                        r,
                        style,
                        self.scale,
                        Some(window_clip),
                    );
                }

                if let Some(star_rect) = layout.star_rect {
                    let r = RectF::new(
                        star_rect.x,
                        star_rect.y + y_offset,
                        star_rect.w,
                        star_rect.h,
                    );
                    let mut style =
                        TextStyle::regular(10.0, color_with_opacity(STAR_COLOR, opacity));
                    style.shadow = shadow;
                    text.draw_text(&mut pixmap, "★", r, style, self.scale, Some(window_clip));
                }

                if !row.detail.is_empty() {
                    let r = RectF::new(
                        layout.detail_rect.x,
                        layout.detail_rect.y + y_offset,
                        layout.detail_rect.w,
                        layout.detail_rect.h,
                    );
                    let mut style = TextStyle::regular(12.0, detail_color);
                    style.wrap = true;
                    style.shadow = shadow;
                    text.draw_text(
                        &mut pixmap,
                        &row.detail,
                        r,
                        style,
                        self.scale,
                        Some(window_clip),
                    );
                }

                if !row.time_text.is_empty() {
                    let r = RectF::new(
                        layout.time_rect.x,
                        layout.time_rect.y + y_offset,
                        layout.time_rect.w,
                        layout.time_rect.h,
                    );
                    let mut style = TextStyle::regular(11.0, time_color);
                    style.shadow = shadow;
                    text.draw_text(
                        &mut pixmap,
                        &row.time_text,
                        r,
                        style,
                        self.scale,
                        Some(window_clip),
                    );
                }
            });
        }

        // Convert premultiplied RGBA -> premultiplied BGRA
        for (src, dst) in pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(out.as_chunks_mut::<4>().0)
        {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }
        true
    }

    pub fn is_animating(&self) -> bool {
        self.dirty || self.is_animating_at(Instant::now())
    }

    fn is_animating_at(&self, now: Instant) -> bool {
        self.entered_at
            .values()
            .any(|start| now.saturating_duration_since(*start) < OPACITY_ANIM_DURATION)
    }

    pub fn pointer_moved(&mut self, x: f32, y: f32) {
        let (lx, ly) = self.logical(x, y);
        if let Some(press) = self.active_press.as_mut() {
            if !press.drag_started
                && ((lx - press.start_x).abs() > DRAG_THRESHOLD_LOGICAL
                    || (ly - press.start_y).abs() > DRAG_THRESHOLD_LOGICAL)
            {
                press.drag_started = true;
                self.actions.push(DesktopWidgetAction::Drag);
            }
        }
    }

    pub fn pointer_pressed(&mut self, x: f32, y: f32) {
        let (lx, ly) = self.logical(x, y);
        if let Some(target) = self.hit_test(lx, ly) {
            self.active_press = Some(ActivePress {
                target,
                start_x: lx,
                start_y: ly,
                drag_started: false,
            });
        } else {
            self.active_press = None;
            self.actions.push(DesktopWidgetAction::Drag);
        }
    }

    pub fn pointer_released(&mut self, x: f32, y: f32) {
        let (lx, ly) = self.logical(x, y);
        if let Some(press) = self.active_press.take() {
            if !press.drag_started && self.hit_test(lx, ly) == Some(press.target) {
                match press.target {
                    HitTarget::Actor(id) => self.actions.push(DesktopWidgetAction::Actor(id)),
                    HitTarget::Detail(id) => self.actions.push(DesktopWidgetAction::Detail(id)),
                }
            }
        }
    }

    pub fn pointer_left(&mut self) {
        self.active_press = None;
    }

    pub fn take_actions(&mut self) -> Vec<DesktopWidgetAction> {
        std::mem::take(&mut self.actions)
    }

    fn logical(&self, x: f32, y: f32) -> (f32, f32) {
        (x / self.scale, y / self.scale)
    }

    fn hit_test(&self, lx: f32, ly: f32) -> Option<HitTarget> {
        let logical_h = self.height as f32 / self.scale;
        if ly < 0.0 || ly >= logical_h {
            return None;
        }
        for layout in &self.layouts {
            if let Some(actor_rect) = layout.actor_rect {
                let mut combined = actor_rect;
                if let Some(star_rect) = layout.star_rect {
                    combined.w = (star_rect.x + star_rect.w) - actor_rect.x;
                }
                if combined.contains(lx, ly) {
                    return Some(HitTarget::Actor(layout.id));
                }
            }
            if layout.detail_hit_rect.contains(lx, ly) {
                return Some(HitTarget::Detail(layout.id));
            }
        }
        None
    }

    fn recompute_layout(&mut self) {
        let logical_w = self.width as f32 / self.scale;
        let logical_h = self.height as f32 / self.scale;
        let scale = self.scale;

        let mut raw_rows: Vec<(RowLayout, f32)> = Vec::with_capacity(self.rows.len());
        with_text_engine(|text| {
            let (_, line_height) = text.measure_single_line("Ay", 12.0, 400.0, scale);
            let (_, time_line_height) = text.measure_single_line("0", 11.0, 400.0, scale);
            let (star_w, star_h) = text.measure_single_line("★", 10.0, 400.0, scale);
            let star_top = ROW_BASELINE - text.first_baseline("★", 10.0, 400.0, None, scale);
            let time_top = ROW_BASELINE - text.first_baseline("0", 11.0, 400.0, None, scale);
            let spacing = 7.0f32;

            for row in &self.rows {
                let mut x = 10.0f32;
                let mut max_item_h = 0.0f32;

                let avatar_rect = if row.show_avatar_slot {
                    let r = RectF::new(x, AVATAR_TOP, AVATAR_SIZE, AVATAR_SIZE);
                    x += 16.0 + spacing;
                    max_item_h = max_item_h.max(16.0);
                    Some(r)
                } else {
                    None
                };

                let (actor_rect, star_rect) = if !row.actor.is_empty() {
                    let (aw, ah) = text.measure_single_line(&row.actor, 12.0, 600.0, scale);
                    let top =
                        ROW_BASELINE - text.first_baseline(&row.actor, 12.0, 600.0, None, scale);
                    let ar = RectF::new(x, top, aw, ah);
                    let total_actor_w = if row.favorite { aw + 3.0 + star_w } else { aw };
                    let sr =
                        row.favorite
                            .then_some(RectF::new(x + aw + 3.0, star_top, star_w, star_h));
                    x += total_actor_w + spacing;
                    max_item_h = max_item_h.max(top + ah - 3.0);
                    (Some(ar), sr)
                } else {
                    (None, None)
                };

                let (time_w, _) = if row.time_text.is_empty() {
                    (0.0, 0.0)
                } else {
                    text.measure_single_line(&row.time_text, 11.0, 400.0, scale)
                };

                let right_reserved = 10.0 + time_w + spacing;
                let detail_w = (logical_w - x - right_reserved).max(24.0);
                let (detail_pref_w, detail_h) = if row.detail.is_empty() {
                    (0.0, line_height)
                } else {
                    let (single_w, _) = text.measure_single_line(&row.detail, 12.0, 400.0, scale);
                    let (_, wrapped_h, _) =
                        text.measure_wrapped(&row.detail, 12.0, 400.0, detail_w, scale);
                    (single_w, wrapped_h)
                };
                let detail_text = if row.detail.is_empty() {
                    "Ay"
                } else {
                    &row.detail
                };
                let detail_top = ROW_BASELINE
                    - text.first_baseline(detail_text, 12.0, 400.0, Some(detail_w), scale);
                max_item_h = max_item_h.max(detail_top + detail_h - 3.0);

                max_item_h = max_item_h.max(time_top - 3.0 + time_line_height);

                let row_h = 3.0 + max_item_h + 2.0;
                let detail_rect = RectF::new(x, detail_top, detail_w, detail_h);
                let detail_hit_rect =
                    RectF::new(x, 3.0, detail_w.min(detail_pref_w).max(0.0), max_item_h);
                let time_rect = RectF::new(
                    (logical_w - 10.0 - time_w).max(x + detail_w + spacing),
                    time_top,
                    time_w,
                    time_line_height,
                );

                raw_rows.push((
                    RowLayout {
                        id: row.id,
                        row_rect: RectF::new(0.0, 0.0, logical_w, row_h),
                        avatar_rect,
                        actor_rect,
                        star_rect,
                        detail_rect,
                        detail_hit_rect,
                        time_rect,
                    },
                    row_h,
                ));
            }
        });

        let total_h: f32 = raw_rows.iter().map(|(_, h)| *h).sum();
        let mut cursor_y = if self.newest_on_top {
            6.0
        } else {
            logical_h - total_h - 6.0
        };

        self.layouts = raw_rows
            .into_iter()
            .map(|(mut layout, row_h)| {
                let dy = cursor_y;
                layout.row_rect.y = dy;
                if let Some(ref mut r) = layout.avatar_rect {
                    r.y += dy;
                }
                if let Some(ref mut r) = layout.actor_rect {
                    r.y += dy;
                }
                if let Some(ref mut r) = layout.star_rect {
                    r.y += dy;
                }
                layout.detail_rect.y += dy;
                layout.detail_hit_rect.y += dy;
                layout.time_rect.y += dy;
                cursor_y += row_h;
                layout
            })
            .collect();
    }
}

fn ease_out(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}
