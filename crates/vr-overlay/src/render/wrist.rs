use std::cmp::Ordering;

use crate::{
    Color, DeviceChip, DeviceRole, DeviceStatus, FeedAccent, FeedKind, FeedLine, FeedRelation,
    FeedSeverity, FeedStatusDot, RgbaFrame, WristSurfaceModel,
};

use super::canvas::{with_text_engine, HAlign, RectF, TextStyle, VAlign};
use super::scene::{rasterize_scene, DrawQuad, OverlayScene, SceneRect};

const WRIST_TEXT: Color = Color::rgba(238, 238, 238, 255);
const WRIST_FRIEND_TEXT: Color = Color::rgba(246, 246, 246, 255);
const WRIST_FAVORITE_TEXT: Color = Color::rgba(245, 205, 84, 255);
const WRIST_MUTED_TEXT: Color = Color::rgba(168, 168, 168, 255);
const WRIST_MUTED_TEXT_ON_TRANSPARENT: Color = Color::rgba(205, 205, 205, 255);
const WRIST_LOW: Color = Color::rgba(245, 158, 11, 255);
const WRIST_CRITICAL: Color = Color::rgba(239, 68, 68, 255);
const WRIST_NORMAL: Color = Color::rgba(34, 197, 94, 255);
const WRIST_CHARGING: Color = Color::rgba(56, 189, 248, 255);
const WRIST_WARNING: Color = Color::rgba(251, 191, 36, 255);
const WRIST_FEED_ONLINE: Color = Color::rgba(46, 211, 25, 255);
const WRIST_FEED_LOCATION: Color = Color::rgba(14, 165, 233, 255);
const WRIST_FEED_OFFLINE: Color = Color::rgba(148, 163, 184, 255);
const WRIST_STATUS_ACTIVE: Color = Color::rgba(46, 211, 25, 255);
const WRIST_STATUS_JOIN_ME: Color = Color::rgba(0, 184, 255, 255);
const WRIST_STATUS_ASK_ME: Color = Color::rgba(233, 124, 3, 255);
const WRIST_STATUS_BUSY: Color = Color::rgba(200, 9, 40, 255);

const EDGE_COLOR: Color = Color::rgba(0xff, 0xff, 0xff, 0x24);
const DIVIDER_COLOR: Color = Color::rgba(0xff, 0xff, 0xff, 0x1f);
const NOW_PLAYING_ACCENT: Color = Color::rgba(0x38, 0xbd, 0xf8, 0xff);

const HEADER_HEIGHT: f32 = 44.0;
const DEVICE_GAP: f32 = 4.0;
const DEVICE_SPACING: f32 = 10.0;
const BATTERY_WIDTH: f32 = 23.0;
const DEVICE_LABEL_SIZE: f32 = 14.0;
const DEVICE_PERCENT_SIZE: f32 = 12.0;
const FOOTER_HEIGHT: f32 = 34.0;
const ROW_HEIGHT: f32 = 38.0;
const FEED_TOP: f32 = 49.0;
const NOW_PLAYING_PADDING: f32 = 8.0;
const NOW_PLAYING_METER_HEIGHT: f32 = 14.0;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct WristDeviceItem {
    pub(super) label: String,
    pub(super) percent: String,
    pub(super) label_color: Color,
    pub(super) percent_color: Color,
    pub(super) battery_color: Color,
    pub(super) battery_fill: f32,
    pub(super) show_percent: bool,
    pub(super) show_battery: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct WristFeedItem {
    pub(super) time: String,
    pub(super) actor: String,
    pub(super) detail: String,
    pub(super) actor_color: Color,
    pub(super) detail_color: Color,
    pub(super) accent_color: Color,
    pub(super) has_actor: bool,
    pub(super) show_accent: bool,
    pub(super) status_color: Color,
    pub(super) show_status_dot: bool,
}

pub struct WristRenderer {
    last_model: Option<WristSurfaceModel>,
    last_scene: Option<OverlayScene>,
    last_frame: Option<RgbaFrame>,
    render_count: u64,
}

impl WristRenderer {
    pub fn new() -> Self {
        Self {
            last_model: None,
            last_scene: None,
            last_frame: None,
            render_count: 0,
        }
    }

    pub fn render_scene(&mut self, model: &WristSurfaceModel) -> Result<OverlayScene, String> {
        if self.last_model.as_ref() == Some(model) {
            if let Some(scene) = self.last_scene.clone() {
                return Ok(scene);
            }
        }
        let scene = build_wrist_scene(model)?;
        self.last_model = Some(model.clone());
        self.last_scene = Some(scene.clone());
        self.last_frame = None;
        self.render_count += 1;
        Ok(scene)
    }

    pub fn render(&mut self, model: &WristSurfaceModel) -> Result<RgbaFrame, String> {
        if self.last_model.as_ref() == Some(model) {
            if let Some(frame) = self.last_frame.clone() {
                return Ok(frame);
            }
        }
        let scene = self.render_scene(model)?;
        let frame = rasterize_scene(&scene)?;
        self.last_frame = Some(frame.clone());
        Ok(frame)
    }

    #[cfg(test)]
    pub fn render_count(&self) -> u64 {
        self.render_count
    }
}

impl Default for WristRenderer {
    fn default() -> Self {
        Self::new()
    }
}

pub(super) fn fit_wrist_device_items(model: &WristSurfaceModel) -> Vec<WristDeviceItem> {
    let strip_width = (model.size.width as f32 - 36.0).max(0.0);
    let device_room = (strip_width - 16.0).max(0.0);
    let tracker_count = model
        .devices
        .iter()
        .filter(|device| device.role == DeviceRole::Tracker)
        .count();
    (1..=tracker_count)
        .rev()
        .map(|shown_trackers| wrist_device_items(model, shown_trackers))
        .find(|items| devices_fit(items, device_room))
        .unwrap_or_else(|| wrist_device_items(model, 0))
}

fn devices_fit(items: &[WristDeviceItem], device_room: f32) -> bool {
    with_text_engine(|text| {
        let mut total = 0.0f32;
        for (idx, item) in items.iter().enumerate() {
            if idx > 0 {
                total += DEVICE_SPACING;
            }
            let (label_w, _) = text.measure_single_line(&item.label, DEVICE_LABEL_SIZE, 600.0, 1.0);
            total += label_w;
            if item.show_percent {
                let (pct_w, _) =
                    text.measure_single_line(&item.percent, DEVICE_PERCENT_SIZE, 400.0, 1.0);
                total += DEVICE_GAP + pct_w;
            }
            if item.show_battery {
                total += DEVICE_GAP + BATTERY_WIDTH;
            }
        }
        total <= device_room
    })
}

pub fn build_wrist_scene(model: &WristSurfaceModel) -> Result<OverlayScene, String> {
    if model.size.width == 0 || model.size.height == 0 {
        return Err(format!(
            "invalid panel size {}x{}",
            model.size.width, model.size.height
        ));
    }
    let width = model.size.width as f32;
    let height = model.size.height as f32;

    let bg_color = if model.dark_background {
        Color::rgba(0x0d, 0x11, 0x17, 0xf2)
    } else {
        Color::rgba(0x0d, 0x11, 0x17, 0xb8)
    };
    let muted_color = if model.dark_background {
        Color::rgba(0xae, 0xb6, 0xc2, 0xff)
    } else {
        Color::rgba(0xd5, 0xdb, 0xe4, 0xff)
    };
    let quiet_color = if model.dark_background {
        Color::rgba(0x7f, 0x89, 0x96, 0xff)
    } else {
        Color::rgba(0xc3, 0xca, 0xd4, 0xff)
    };
    let now_playing_title_color = if model.dark_background {
        Color::rgba(0xd5, 0xdb, 0xe4, 0xff)
    } else {
        Color::rgba(0xe6, 0xeb, 0xf1, 0xff)
    };

    let devices = fit_wrist_device_items(model);
    let feed_items: Vec<WristFeedItem> = model
        .feed_rows
        .iter()
        .map(|row| wrist_feed_item(row, model.dark_background))
        .collect();

    let now_playing = model
        .now_playing
        .as_ref()
        .filter(|np| !np.title.is_empty());

    let (now_playing_height, now_playing_title_h, now_playing_truncated, ellipsis_w) =
        if let Some(np) = now_playing {
            with_text_engine(|text| {
                let (ell_w, _) = text.measure_single_line("…", 14.0, 400.0, 1.0);
                let ell_slot = ell_w + 4.0;
                let title_w = (width - 36.0 - ell_slot).max(16.0);
                let (title_h, truncated) =
                    text.measure_wrapped_clamped(&np.title, 14.0, 400.0, title_w, 2, 1.0);
                let total_h =
                    NOW_PLAYING_PADDING * 2.0 + title_h + 6.0 + NOW_PLAYING_METER_HEIGHT;
                (total_h, title_h, truncated, ell_slot)
            })
        } else {
            (0.0, 0.0, false, 0.0)
        };

    let avail_feed_h = (height - FEED_TOP - now_playing_height - FOOTER_HEIGHT).max(0.0);
    let visible_rows = feed_items
        .len()
        .min((avail_feed_h / ROW_HEIGHT).floor() as usize);

    let panel_height = (if visible_rows > 0 {
        FEED_TOP + visible_rows as f32 * ROW_HEIGHT
    } else {
        HEADER_HEIGHT
    }) + now_playing_height
        + FOOTER_HEIGHT;
    let panel_rect = SceneRect::new(0.0, 0.0, width, panel_height.min(height));
    let panel_radius = 18.0;

    let mut attempt = 0;
    loop {
        let mut quads = Vec::new();
        let start_gen = with_text_engine(|text| text.atlas_generation());

        // Panel background
        quads.push(DrawQuad::rounded_rect(
            panel_rect,
            panel_radius,
            bg_color,
            SceneRect::empty(),
            0.0,
        ));

        // Header divider & footer divider
        quads.push(DrawQuad::rounded_rect(
            SceneRect::new(0.0, HEADER_HEIGHT, width, 1.0),
            0.0,
            DIVIDER_COLOR,
            panel_rect,
            panel_radius,
        ));
        quads.push(DrawQuad::rounded_rect(
            SceneRect::new(0.0, panel_rect.h - FOOTER_HEIGHT, width, 1.0),
            0.0,
            DIVIDER_COLOR,
            panel_rect,
            panel_radius,
        ));

        // Device strip
        let strip_rect = RectF::new(18.0, 10.0, (width - 36.0).max(0.0), 24.0);
        let strip_clip = SceneRect::new(strip_rect.x, strip_rect.y, strip_rect.w, strip_rect.h)
            .intersect(panel_rect);
        with_text_engine(|text| {
            let mut cursor_x = strip_rect.x;
            for (idx, item) in devices.iter().enumerate() {
                if idx > 0 {
                    cursor_x += DEVICE_SPACING;
                }
                let (label_w, _) =
                    text.measure_single_line(&item.label, DEVICE_LABEL_SIZE, 600.0, 1.0);
                let mut label_style = TextStyle::semibold(DEVICE_LABEL_SIZE, item.label_color);
                label_style.v_align = VAlign::Center;
                text.emit_text_quads(
                    &mut quads,
                    &item.label,
                    RectF::new(cursor_x, strip_rect.y, label_w + 2.0, strip_rect.h),
                    label_style,
                    1.0,
                    strip_clip,
                    0.0,
                );
                cursor_x += label_w;

                if item.show_percent {
                    cursor_x += DEVICE_GAP;
                    let (pct_w, _) =
                        text.measure_single_line(&item.percent, DEVICE_PERCENT_SIZE, 400.0, 1.0);
                    let mut pct_style = TextStyle::regular(DEVICE_PERCENT_SIZE, item.percent_color);
                    pct_style.v_align = VAlign::Center;
                    text.emit_text_quads(
                        &mut quads,
                        &item.percent,
                        RectF::new(cursor_x, strip_rect.y, pct_w + 2.0, strip_rect.h),
                        pct_style,
                        1.0,
                        strip_clip,
                        0.0,
                    );
                    cursor_x += pct_w;
                }

                if item.show_battery {
                    cursor_x += DEVICE_GAP;
                    if cursor_x + BATTERY_WIDTH <= strip_rect.x + strip_rect.w {
                        quads.push(DrawQuad::rounded_rect_stroke(
                            SceneRect::new(cursor_x, strip_rect.y + 7.0, 18.0, 10.0),
                            2.0,
                            2.0,
                            item.battery_color,
                            panel_rect,
                            panel_radius,
                        ));
                        let fill_w = (12.0 * item.battery_fill.clamp(0.0, 1.0)).max(0.0);
                        if fill_w > 0.0 {
                            quads.push(DrawQuad::rounded_rect(
                                SceneRect::new(cursor_x + 3.0, strip_rect.y + 10.0, fill_w, 4.0),
                                1.0,
                                item.battery_color,
                                panel_rect,
                                panel_radius,
                            ));
                        }
                        quads.push(DrawQuad::rounded_rect(
                            SceneRect::new(cursor_x + 18.0, strip_rect.y + 10.0, 3.0, 4.0),
                            1.0,
                            item.battery_color,
                            panel_rect,
                            panel_radius,
                        ));
                    }
                    cursor_x += BATTERY_WIDTH;
                }
            }
        });

        // Feed rows
        with_text_engine(|text| {
            let row_w = (width - 28.0).max(0.0);
            for (index, line) in feed_items.iter().take(visible_rows).enumerate() {
                let row_x = 14.0;
                let row_y = FEED_TOP + index as f32 * ROW_HEIGHT;

                if line.show_accent {
                    quads.push(DrawQuad::rounded_rect(
                        SceneRect::new(row_x, row_y + 8.0, 3.0, 22.0),
                        2.0,
                        line.accent_color,
                        panel_rect,
                        panel_radius,
                    ));
                }

                let mut time_style = TextStyle::regular(13.0, quiet_color);
                time_style.v_align = VAlign::Center;
                let time_rect = RectF::new(row_x + 11.0, row_y, 42.0, 37.0);
                let time_clip =
                    SceneRect::new(time_rect.x, time_rect.y, time_rect.w, time_rect.h)
                        .intersect(panel_rect);
                text.emit_text_quads(
                    &mut quads,
                    &line.time,
                    time_rect,
                    time_style,
                    1.0,
                    time_clip,
                    0.0,
                );

                let content_x = row_x + 62.0;
                let content_w = (row_w - 62.0).max(0.0);
                let mut cursor_x = content_x;
                let spacing = 5.0;

                if line.has_actor {
                    let (actor_nat_w, _) = text.measure_single_line(&line.actor, 16.0, 600.0, 1.0);
                    let actor_w = actor_nat_w.min(content_w * 0.45);
                    let actor_rect = RectF::new(cursor_x, row_y, actor_w, 37.0);
                    let actor_clip =
                        SceneRect::new(actor_rect.x, actor_rect.y, actor_rect.w, actor_rect.h)
                            .intersect(panel_rect);
                    let mut actor_style = TextStyle::semibold(16.0, line.actor_color);
                    actor_style.v_align = VAlign::Center;
                    actor_style.elide = true;
                    text.emit_text_quads(
                        &mut quads,
                        &line.actor,
                        actor_rect,
                        actor_style,
                        1.0,
                        actor_clip,
                        0.0,
                    );
                    cursor_x += actor_w + spacing;
                }

                if line.show_status_dot {
                    quads.push(DrawQuad::rounded_rect(
                        SceneRect::new(cursor_x, row_y + (37.0 - 10.0) * 0.5, 10.0, 10.0),
                        5.0,
                        line.status_color,
                        panel_rect,
                        panel_radius,
                    ));
                    cursor_x += 10.0 + spacing;
                }

                let detail_w = (content_x + content_w - cursor_x).max(0.0);
                if detail_w > 0.0 && !line.detail.is_empty() {
                    let detail_rect = RectF::new(cursor_x, row_y, detail_w, 37.0);
                    let detail_clip =
                        SceneRect::new(detail_rect.x, detail_rect.y, detail_rect.w, detail_rect.h)
                            .intersect(panel_rect);
                    let mut detail_style = TextStyle::regular(16.0, line.detail_color);
                    detail_style.v_align = VAlign::Center;
                    detail_style.elide = true;
                    text.emit_text_quads(
                        &mut quads,
                        &line.detail,
                        detail_rect,
                        detail_style,
                        1.0,
                        detail_clip,
                        0.0,
                    );
                }
            }
        });

        // Now playing section
        if let Some(np) = now_playing {
            let np_y = panel_rect.h - FOOTER_HEIGHT - now_playing_height;
            quads.push(DrawQuad::rounded_rect(
                SceneRect::new(0.0, np_y, width, 1.0),
                0.0,
                DIVIDER_COLOR,
                panel_rect,
                panel_radius,
            ));
            with_text_engine(|text| {
                let title_w = (width - 36.0 - ellipsis_w).max(16.0);
                let title_rect =
                    RectF::new(18.0, np_y + NOW_PLAYING_PADDING, title_w, now_playing_title_h);
                let title_clip =
                    SceneRect::new(title_rect.x, title_rect.y, title_rect.w, title_rect.h)
                        .intersect(panel_rect);
                let mut title_style = TextStyle::regular(14.0, now_playing_title_color);
                title_style.wrap = true;
                title_style.max_lines = Some(2);
                text.emit_text_quads(
                    &mut quads,
                    &np.title,
                    title_rect,
                    title_style,
                    1.0,
                    title_clip,
                    0.0,
                );
                if now_playing_truncated {
                    let ell_rect = RectF::new(
                        width - 18.0 - ellipsis_w,
                        np_y + NOW_PLAYING_PADDING + now_playing_title_h * 0.5,
                        ellipsis_w,
                        now_playing_title_h * 0.5,
                    );
                    let mut ell_style = TextStyle::regular(14.0, now_playing_title_color);
                    ell_style.h_align = HAlign::Right;
                    text.emit_text_quads(
                        &mut quads,
                        "…",
                        ell_rect,
                        ell_style,
                        1.0,
                        panel_rect,
                        panel_radius,
                    );
                }

                let meter_y = np_y + NOW_PLAYING_PADDING + now_playing_title_h + 6.0;
                let (time_w, _) = text.measure_single_line(&np.time_text, 12.0, 400.0, 1.0);
                let bar_w = (width - 36.0 - time_w - 10.0).max(0.0);
                if let Some(permille) = np.progress_permille {
                    if bar_w > 0.0 {
                        let bar_rect = SceneRect::new(
                            18.0,
                            meter_y + (NOW_PLAYING_METER_HEIGHT - 3.0) * 0.5,
                            bar_w,
                            3.0,
                        );
                        quads.push(DrawQuad::rounded_rect(
                            bar_rect,
                            2.0,
                            DIVIDER_COLOR,
                            panel_rect,
                            panel_radius,
                        ));
                        let ratio = (f32::from(permille) / 1000.0).clamp(0.0, 1.0);
                        let fill_rect =
                            SceneRect::new(bar_rect.x, bar_rect.y, bar_rect.w * ratio, bar_rect.h);
                        quads.push(DrawQuad::rounded_rect(
                            fill_rect,
                            2.0,
                            NOW_PLAYING_ACCENT,
                            panel_rect,
                            panel_radius,
                        ));
                    }
                }
                if !np.time_text.is_empty() {
                    let time_rect = RectF::new(
                        width - 18.0 - time_w,
                        meter_y,
                        time_w + 2.0,
                        NOW_PLAYING_METER_HEIGHT,
                    );
                    let mut time_style = TextStyle::regular(12.0, quiet_color);
                    time_style.v_align = VAlign::Center;
                    text.emit_text_quads(
                        &mut quads,
                        &np.time_text,
                        time_rect,
                        time_style,
                        1.0,
                        panel_rect,
                        panel_radius,
                    );
                }
            });
        }

        // Footer
        let footer_y = panel_rect.h - 24.0;
        with_text_engine(|text| {
            let left_rect = RectF::new(18.0, footer_y, 128.0, 17.0);
            let left_clip = SceneRect::new(left_rect.x, left_rect.y, left_rect.w, left_rect.h)
                .intersect(panel_rect);
            text.emit_text_quads(
                &mut quads,
                &model.footer.left,
                left_rect,
                TextStyle::regular(12.0, muted_color),
                1.0,
                left_clip,
                0.0,
            );

            let center_rect = RectF::new(width * 0.5 - 120.0, footer_y, 240.0, 17.0);
            let center_clip =
                SceneRect::new(center_rect.x, center_rect.y, center_rect.w, center_rect.h)
                    .intersect(panel_rect);
            let mut center_style = TextStyle::regular(12.0, muted_color);
            center_style.h_align = HAlign::Center;
            center_style.elide = true;
            text.emit_text_quads(
                &mut quads,
                &model.footer.center,
                center_rect,
                center_style,
                1.0,
                center_clip,
                0.0,
            );

            let right_rect = RectF::new(width - 114.0, footer_y, 96.0, 17.0);
            let right_clip =
                SceneRect::new(right_rect.x, right_rect.y, right_rect.w, right_rect.h)
                    .intersect(panel_rect);
            let mut right_style = TextStyle::regular(12.0, muted_color);
            right_style.h_align = HAlign::Right;
            text.emit_text_quads(
                &mut quads,
                &model.footer.right,
                right_rect,
                right_style,
                1.0,
                right_clip,
                0.0,
            );
        });

        // Outer edge border drawn last on top
        quads.push(DrawQuad::rounded_rect_stroke(
            panel_rect,
            panel_radius,
            1.0,
            EDGE_COLOR,
            SceneRect::empty(),
            0.0,
        ));

        let (end_gen, atlas) = with_text_engine(|text| {
            let gen = text.atlas_generation();
            if gen == start_gen {
                text.normalize_scene_uvs(&mut quads);
            }
            (gen, text.atlas_snapshot())
        });
        if end_gen != start_gen && attempt == 0 {
            attempt += 1;
            continue;
        }
        return Ok(OverlayScene {
            size: model.size,
            scale: 1.0,
            quads,
            images: Vec::new(),
            atlas,
        });
    }
}

#[derive(Clone, Debug)]
pub(super) struct WristDeviceToken {
    pub(super) label: String,
    status: DeviceStatus,
    battery_percent: Option<u8>,
    collapsed: bool,
    draw_battery: bool,
}

impl WristDeviceToken {
    fn specific(device: &DeviceChip, label: String) -> Self {
        Self {
            label,
            status: device.status,
            battery_percent: device.battery_percent,
            collapsed: false,
            draw_battery: device.battery_percent.is_some(),
        }
    }

    fn collapsed_trackers(trackers: &[&DeviceChip]) -> Self {
        let status = match trackers.first() {
            Some(device) if is_abnormal_device_status(device.status) => device.status,
            _ => DeviceStatus::Normal,
        };
        let battery_percent = trackers
            .iter()
            .filter_map(|device| device.battery_percent)
            .min();
        Self {
            label: format!("T×{}", trackers.len()),
            status,
            battery_percent,
            collapsed: true,
            draw_battery: battery_percent.is_some(),
        }
    }

    fn percent_text(&self, show_percent: bool) -> Option<String> {
        if !show_percent {
            return None;
        }
        self.battery_percent.map(|percent| {
            if self.status == DeviceStatus::Charging {
                format!("{percent}% ⚡")
            } else {
                format!("{percent}%")
            }
        })
    }
}

fn wrist_device_items(model: &WristSurfaceModel, shown_trackers: usize) -> Vec<WristDeviceItem> {
    wrist_device_tokens(&model.devices, shown_trackers)
        .iter()
        .map(|token| wrist_device_item(token, model.show_battery_percent, model.dark_background))
        .collect()
}

pub(super) fn wrist_muted_text(dark_background: bool) -> Color {
    if dark_background {
        WRIST_MUTED_TEXT
    } else {
        WRIST_MUTED_TEXT_ON_TRANSPARENT
    }
}

pub(super) fn wrist_device_tokens(
    devices: &[DeviceChip],
    shown_trackers: usize,
) -> Vec<WristDeviceToken> {
    let mut tokens = Vec::new();
    push_wrist_role_token(&mut tokens, devices, DeviceRole::Hmd, "HMD");
    push_wrist_role_token(&mut tokens, devices, DeviceRole::LeftController, "L");
    push_wrist_role_token(&mut tokens, devices, DeviceRole::RightController, "R");

    let mut trackers = devices
        .iter()
        .filter(|device| device.role == DeviceRole::Tracker)
        .collect::<Vec<_>>();
    trackers.sort_by(|left, right| {
        let left_abnormal = is_abnormal_device_status(left.status);
        let right_abnormal = is_abnormal_device_status(right.status);
        right_abnormal
            .cmp(&left_abnormal)
            .then_with(|| {
                if left_abnormal {
                    right.priority.cmp(&left.priority)
                } else {
                    Ordering::Equal
                }
            })
            .then_with(|| tracker_index(&left.label).cmp(&tracker_index(&right.label)))
    });
    let shown_trackers = shown_trackers.min(trackers.len());
    for device in &trackers[..shown_trackers] {
        tokens.push(WristDeviceToken::specific(device, device.label.clone()));
    }
    if shown_trackers < trackers.len() {
        tokens.push(WristDeviceToken::collapsed_trackers(
            &trackers[shown_trackers..],
        ));
    }

    for device in devices
        .iter()
        .filter(|device| {
            device.role == DeviceRole::Other && is_abnormal_device_status(device.status)
        })
        .take(2)
    {
        tokens.push(WristDeviceToken::specific(device, device.label.clone()));
    }
    tokens
}

fn push_wrist_role_token(
    tokens: &mut Vec<WristDeviceToken>,
    devices: &[DeviceChip],
    role: DeviceRole,
    label: &str,
) {
    if let Some(device) = devices.iter().find(|device| device.role == role) {
        tokens.push(WristDeviceToken::specific(device, label.to_string()));
    }
}

pub(super) fn wrist_device_item(
    token: &WristDeviceToken,
    show_percent: bool,
    dark_background: bool,
) -> WristDeviceItem {
    let percent = token.percent_text(show_percent).unwrap_or_default();
    let muted = wrist_muted_text(dark_background);
    let label_color = if token.collapsed && is_abnormal_device_status(token.status) {
        wrist_status_color(token.status)
    } else {
        muted
    };
    let percent_color = if is_abnormal_device_status(token.status) {
        wrist_status_color(token.status)
    } else {
        muted
    };
    WristDeviceItem {
        label: token.label.clone(),
        percent: percent.clone(),
        label_color,
        percent_color,
        battery_color: wrist_status_color(token.status),
        battery_fill: battery_fill_ratio(token.battery_percent),
        show_percent: !percent.is_empty(),
        show_battery: token.draw_battery
            && (percent.is_empty() || is_abnormal_device_status(token.status)),
    }
}

fn tracker_index(label: &str) -> u32 {
    label
        .trim()
        .strip_prefix('T')
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(u32::MAX)
}

fn battery_fill_ratio(battery_percent: Option<u8>) -> f32 {
    battery_percent
        .map(|percent| (percent as f32 / 100.0).clamp(0.0, 1.0))
        .unwrap_or(0.0)
}

fn is_abnormal_device_status(status: DeviceStatus) -> bool {
    matches!(
        status,
        DeviceStatus::LowBattery
            | DeviceStatus::CriticalBattery
            | DeviceStatus::TrackingWarning
            | DeviceStatus::Disconnected
    )
}

fn wrist_status_color(status: DeviceStatus) -> Color {
    match status {
        DeviceStatus::Normal => WRIST_NORMAL,
        DeviceStatus::Charging => WRIST_CHARGING,
        DeviceStatus::LowBattery => WRIST_LOW,
        DeviceStatus::CriticalBattery | DeviceStatus::Disconnected => WRIST_CRITICAL,
        DeviceStatus::TrackingWarning => WRIST_WARNING,
    }
}

pub(super) fn wrist_feed_item(row: &FeedLine, dark_background: bool) -> WristFeedItem {
    let actor = row.actor_text.trim();
    let (actor, detail, has_actor) = if actor.is_empty() || row.relation == FeedRelation::None {
        ("", row.detail.trim().to_string(), false)
    } else {
        (actor, detail_without_actor(row.detail.trim(), actor), true)
    };
    let (accent_color, show_accent) = wrist_feed_accent(row, dark_background);
    WristFeedItem {
        time: row.time_text.trim().to_string(),
        actor: actor.to_string(),
        detail,
        actor_color: wrist_relation_color(row.relation),
        detail_color: wrist_detail_color(row, dark_background),
        accent_color,
        has_actor,
        show_accent,
        status_color: row.status_dot.map_or(WRIST_TEXT, wrist_feed_status_color),
        show_status_dot: row.status_dot.is_some(),
    }
}

fn wrist_feed_status_color(status: FeedStatusDot) -> Color {
    match status {
        FeedStatusDot::Active => WRIST_STATUS_ACTIVE,
        FeedStatusDot::JoinMe => WRIST_STATUS_JOIN_ME,
        FeedStatusDot::AskMe => WRIST_STATUS_ASK_ME,
        FeedStatusDot::Busy => WRIST_STATUS_BUSY,
    }
}

fn detail_without_actor(detail: &str, actor: &str) -> String {
    detail
        .strip_prefix(actor)
        .map(str::trim_start)
        .unwrap_or(detail)
        .to_string()
}

fn wrist_relation_color(relation: FeedRelation) -> Color {
    match relation {
        FeedRelation::Favorite => WRIST_FAVORITE_TEXT,
        FeedRelation::Friend => WRIST_FRIEND_TEXT,
        FeedRelation::None => WRIST_TEXT,
    }
}

fn wrist_detail_color(row: &FeedLine, dark_background: bool) -> Color {
    match row.kind {
        FeedKind::Media => wrist_muted_text(dark_background),
        _ => WRIST_TEXT,
    }
}

fn wrist_feed_accent(row: &FeedLine, dark_background: bool) -> (Color, bool) {
    match row.severity {
        FeedSeverity::Important => (WRIST_LOW, true),
        FeedSeverity::Warning => (WRIST_CRITICAL, true),
        FeedSeverity::Normal => match row.accent {
            FeedAccent::Online => (WRIST_FEED_ONLINE, true),
            FeedAccent::Location => (WRIST_FEED_LOCATION, true),
            FeedAccent::Offline => (WRIST_FEED_OFFLINE, true),
            FeedAccent::Muted => (wrist_muted_text(dark_background), true),
            FeedAccent::None => (WRIST_NORMAL, false),
        },
    }
}
