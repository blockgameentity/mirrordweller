use crate::{
    AvatarBitmap, Color, FeedRelation, FeedSeverity, MainSurfaceModel, RgbaFrame, ToastCard,
};

use super::canvas::{
    draw_avatar_bitmap, draw_avatar_placeholder, draw_favorite_star, fill_rounded_rect,
    mask_rounded_rect, new_pixmap, pixmap_to_frame, stroke_rounded_rect_inset, with_text_engine,
    PixelClip, RectF, TextStyle, VAlign,
};

const CARD_COLOR: Color = Color::rgba(0x11, 0x16, 0x1d, 0xff);
const CARD_BORDER_COLOR: Color = Color::rgba(0xff, 0xff, 0xff, 0x24);
const AVATAR_SURFACE_COLOR: Color = Color::rgba(0xff, 0xff, 0xff, 0x0d);
const ACTION_COLOR: Color = Color::rgba(0xd7, 0xdc, 0xe3, 0xff);

const MIN_CARD_WIDTH: f32 = 640.0;
const MAX_CARD_WIDTH: f32 = 860.0;

#[derive(Clone, Debug)]
pub(super) struct HmdToastItem {
    pub(super) actor: String,
    pub(super) action: String,
    pub(super) avatar: Option<AvatarBitmap>,
    pub(super) show_avatar: bool,
    pub(super) is_favorite: bool,
    pub(super) relation_color: Color,
    pub(super) severity_color: Color,
}

pub struct HmdRenderer {
    last_model: Option<MainSurfaceModel>,
    last_frame: Option<RgbaFrame>,
    render_count: u64,
}

impl HmdRenderer {
    pub fn new() -> Self {
        Self {
            last_model: None,
            last_frame: None,
            render_count: 0,
        }
    }

    pub fn render(&mut self, model: &MainSurfaceModel) -> Result<RgbaFrame, String> {
        if self.last_model.as_ref() == Some(model) {
            if let Some(frame) = self.last_frame.clone() {
                return Ok(frame);
            }
        }
        let frame = render_hmd_frame(model)?;
        self.last_model = Some(model.clone());
        self.last_frame = Some(frame.clone());
        self.render_count += 1;
        Ok(frame)
    }

    #[cfg(test)]
    pub fn render_count(&self) -> u64 {
        self.render_count
    }
}

impl Default for HmdRenderer {
    fn default() -> Self {
        Self::new()
    }
}

pub(super) fn hmd_toast_items(model: &MainSurfaceModel) -> Vec<HmdToastItem> {
    let mut items = model
        .toasts
        .iter()
        .rev()
        .take(3)
        .map(|toast| hmd_toast_item(toast, model.accent))
        .collect::<Vec<_>>();
    if model.stack_upward {
        items.reverse();
    }
    items
}

fn hmd_toast_item(toast: &ToastCard, accent: Color) -> HmdToastItem {
    HmdToastItem {
        actor: toast.actor_name.trim().to_string(),
        action: toast.action.clone(),
        avatar: if toast.show_avatar {
            toast.avatar.clone()
        } else {
            None
        },
        show_avatar: toast.show_avatar,
        is_favorite: toast.relation == FeedRelation::Favorite,
        relation_color: hmd_relation_color(toast.relation),
        severity_color: hmd_severity_color(toast.severity, accent),
    }
}

fn hmd_relation_color(relation: FeedRelation) -> Color {
    match relation {
        FeedRelation::Favorite => Color::rgba(245, 205, 84, 255),
        FeedRelation::Friend => Color::rgba(246, 246, 246, 255),
        FeedRelation::None => Color::rgba(238, 238, 238, 255),
    }
}

fn hmd_severity_color(severity: FeedSeverity, accent: Color) -> Color {
    match severity {
        FeedSeverity::Important => Color::rgba(245, 158, 11, 255),
        FeedSeverity::Warning => Color::rgba(239, 68, 68, 255),
        FeedSeverity::Normal => accent,
    }
}

struct MeasuredCard {
    avatar_size: f32,
    avatar_x: f32,
    content_x: f32,
    star_room: f32,
    actor_pref_w: f32,
    single_line: bool,
    card_width: f32,
    card_height: f32,
    content_width: f32,
}

fn measure_card(toast: &HmdToastItem, compact: bool) -> MeasuredCard {
    let avatar_size = if compact { 40.0 } else { 70.0 };
    let avatar_x = if compact { 20.0 } else { 24.0 };
    let content_x = if toast.show_avatar {
        avatar_x + avatar_size + if compact { 16.0 } else { 24.0 }
    } else {
        24.0
    };
    let star_room = if toast.is_favorite {
        if compact { 26.0 } else { 30.0 }
    } else {
        0.0
    };
    let actor_font = if compact { 22.0 } else { 28.0 };
    let (actor_pref_w, action_pref_w) = with_text_engine(|text| {
        let (aw, _) = text.measure_single_line(&toast.actor, actor_font, 600.0, 1.0);
        let (acw, _) = text.measure_single_line(&toast.action, 20.0, 400.0, 1.0);
        (aw, acw)
    });
    let inline_width = actor_pref_w + star_room + 12.0 + action_pref_w;
    let stacked_width = (actor_pref_w + star_room).max(action_pref_w);
    let single_line = compact && content_x + inline_width + 24.0 <= MAX_CARD_WIDTH;
    let raw_width = content_x + if single_line { inline_width } else { stacked_width } + 24.0;
    let card_width = raw_width.clamp(MIN_CARD_WIDTH, MAX_CARD_WIDTH);
    let card_height = if compact {
        if single_line { 60.0 } else { 84.0 }
    } else {
        112.0
    };
    let content_width = (card_width - content_x - 24.0).max(0.0);

    MeasuredCard {
        avatar_size,
        avatar_x,
        content_x,
        star_room,
        actor_pref_w,
        single_line,
        card_width,
        card_height,
        content_width,
    }
}

fn render_hmd_frame(model: &MainSurfaceModel) -> Result<RgbaFrame, String> {
    let mut pixmap = new_pixmap(model.size)?;
    let items = hmd_toast_items(model);
    if items.is_empty() {
        return Ok(pixmap_to_frame(&pixmap, model.size));
    }

    let measured: Vec<MeasuredCard> = items
        .iter()
        .map(|item| measure_card(item, model.compact))
        .collect();
    let newest_idx = if model.stack_upward {
        measured.len() - 1
    } else {
        0
    };
    let base_h = if model.compact { 60.0 } else { 112.0 };
    let anchored_padding = 20.0 + (base_h - measured[newest_idx].card_height) * 0.5;
    let spacing = if model.compact { 8.0 } else { 12.0 };

    let total_stack_h: f32 = measured.iter().map(|m| m.card_height).sum::<f32>()
        + spacing * measured.len().saturating_sub(1) as f32;

    let mut y = if model.stack_upward {
        model.size.height as f32 - anchored_padding - total_stack_h
    } else {
        anchored_padding
    };

    let inner_width = (model.size.width as f32 - 40.0).max(0.0);
    let radius = if model.compact { 12.0 } else { 14.0 };
    let actor_font = if model.compact { 22.0 } else { 28.0 };

    for (toast, m) in items.iter().zip(measured.iter()) {
        let card_x = 20.0 + ((inner_width - m.card_width) * 0.5).floor();
        let card_rect = RectF::new(card_x, y.round(), m.card_width.round(), m.card_height);

        fill_rounded_rect(&mut pixmap, card_rect, radius, CARD_COLOR, 1.0, None);
        let card_mask =
            mask_rounded_rect(model.size.width, model.size.height, card_rect, radius, 1.0);
        let card_clip = PixelClip::from_rect(card_rect, 1.0, model.size.width, model.size.height);

        // Severity bar
        let bar_margin = if model.compact { 10.0 } else { 12.0 };
        fill_rounded_rect(
            &mut pixmap,
            RectF::new(
                card_rect.x,
                card_rect.y + bar_margin,
                5.0,
                (card_rect.h - bar_margin * 2.0).max(0.0),
            ),
            3.0,
            toast.severity_color,
            1.0,
            card_mask.as_ref(),
        );

        // Avatar ring + bitmap or placeholder
        if toast.show_avatar {
            let ring_size = m.avatar_size + 8.0;
            let ring_rect = RectF::new(
                card_rect.x + m.avatar_x - 4.0,
                card_rect.y + (card_rect.h - ring_size) * 0.5,
                ring_size,
                ring_size,
            );
            fill_rounded_rect(
                &mut pixmap,
                ring_rect,
                ring_size * 0.5,
                AVATAR_SURFACE_COLOR,
                1.0,
                card_mask.as_ref(),
            );
            stroke_rounded_rect_inset(
                &mut pixmap,
                ring_rect,
                ring_size * 0.5,
                2.0,
                toast.relation_color,
                1.0,
                card_mask.as_ref(),
            );

            let av_x = card_rect.x + m.avatar_x;
            let av_y = card_rect.y + (card_rect.h - m.avatar_size) * 0.5;
            let drew_avatar = toast.avatar.as_ref().is_some_and(|bitmap| {
                draw_avatar_bitmap(&mut pixmap, av_x, av_y, m.avatar_size, bitmap, 1.0, 1.0, true)
            });
            if !drew_avatar {
                draw_avatar_placeholder(&mut pixmap, av_x, av_y, m.avatar_size, 1.0, 1.0);
            }
        }

        // Actor text
        let actor_x = card_rect.x + m.content_x;
        let actor_y = card_rect.y
            + if m.single_line {
                (card_rect.h - 34.0) * 0.5
            } else if model.compact {
                9.0
            } else {
                17.0
            };
        let actor_w = if m.single_line {
            m.actor_pref_w.min(m.content_width * 0.4)
        } else {
            (m.content_width - m.star_room).max(0.0)
        };
        let actor_rect = RectF::new(actor_x, actor_y, actor_w, 34.0);
        with_text_engine(|text| {
            let mut style = TextStyle::semibold(actor_font, toast.relation_color);
            style.v_align = VAlign::Center;
            style.elide = true;
            text.draw_text(
                &mut pixmap,
                &toast.actor,
                actor_rect,
                style,
                1.0,
                Some(
                    PixelClip::from_rect(actor_rect, 1.0, model.size.width, model.size.height)
                        .intersect(card_clip),
                ),
            );
        });

        // Favorite star
        if toast.is_favorite {
            let star_size = if model.compact { 18.0 } else { 22.0 };
            let star_x = card_rect.x + m.content_x + m.actor_pref_w.min(actor_w) + 8.0;
            let star_y = actor_y + (34.0 - star_size) * 0.5;
            draw_favorite_star(&mut pixmap, star_x, star_y, star_size, toast.relation_color, 1.0);
        }

        // Action text
        let inline_offset = actor_w + m.star_room + 12.0;
        let action_x = card_rect.x
            + if m.single_line {
                m.content_x + inline_offset
            } else {
                m.content_x
            };
        let action_y = card_rect.y
            + if m.single_line {
                (card_rect.h - 34.0) * 0.5
            } else if model.compact {
                45.0
            } else {
                59.0
            };
        let action_w = if m.single_line {
            (m.content_width - inline_offset).max(0.0)
        } else {
            m.content_width
        };
        let action_h = if m.single_line { 34.0 } else { 27.0 };
        let action_rect = RectF::new(action_x, action_y, action_w, action_h);
        with_text_engine(|text| {
            let mut style = TextStyle::regular(20.0, ACTION_COLOR);
            style.v_align = VAlign::Center;
            style.elide = true;
            text.draw_text(
                &mut pixmap,
                &toast.action,
                action_rect,
                style,
                1.0,
                Some(
                    PixelClip::from_rect(action_rect, 1.0, model.size.width, model.size.height)
                        .intersect(card_clip),
                ),
            );
        });

        // Card border drawn on top
        stroke_rounded_rect_inset(
            &mut pixmap,
            card_rect,
            radius,
            1.0,
            CARD_BORDER_COLOR,
            1.0,
            None,
        );

        y += m.card_height + spacing;
    }

    Ok(pixmap_to_frame(&pixmap, model.size))
}
