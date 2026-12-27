//! The emoji upload options.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Kit, Select, Slider};

use super::emoji;
use crate::emojianimations::styles;
use crate::i18n;
use crate::state::State;

pub fn options(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let settings = &s.features.gallery.emoji;
    let names = styles();
    let chosen = emoji::style(&settings.animation_style);
    let number = |key: &'static str, label: String, value: u32, min: f32, set: fn(&mut State, u32)| {
        Slider::new(key, value as f32)
            .range(min..=64.0)
            .step(1.0)
            .label(label)
            .value_text(value.to_string())
            .width(240.0)
            .on_change(move |s: &mut State, value, _| set(s, value.round() as u32))
            .build(&crate::ui::bright_knobs(k))
    };
    let mut out = col()
        .w_full()
        .gap(8.0)
        .child(
            text(i18n::display("dialog.gallery_icons.emoji_animation_styles"))
                .font(k.ty.small_medium)
                .color(k.c.text_muted),
        )
        .child(
            Select::new("gallery-emoji-style", &names)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&names))
        .appearance(rune_kit::SelectAppearance::Field)
                .label(i18n::display("dialog.gallery_icons.emoji_animation_styles"))
                .width(240.0)
                .current(Some(chosen))
                .open(s.ui.is_open("gallery-emoji-style"))
                .on_toggle(|s: &mut State| s.ui.toggle("gallery-emoji-style"))
                .on_close(|s: &mut State| s.ui.open = None)
                .on_choose(|s: &mut State, picked: &str, _tx| {
                    s.features.gallery.emoji.animation_style = picked.to_owned();
                    s.ui.open = None;
                })
                .build(k, layer),
        )
        .child(
            Checkbox::new(settings.is_animated)
                .label(i18n::display("dialog.gallery_icons.emoji_animation_type"))
                .on_toggle(|s: &mut State| {
                    s.features.gallery.emoji.is_animated = !s.features.gallery.emoji.is_animated;
                })
                .build(k),
        );
    if settings.is_animated {
        out = out
            .child(number(
                "emoji-fps",
                i18n::display("dialog.gallery_icons.emoji_animation_fps"),
                settings.fps,
                1.0,
                |s, v| s.features.gallery.emoji.fps = v,
            ))
            .child(number(
                "emoji-frames",
                i18n::display("dialog.gallery_icons.emoji_animation_frame_count"),
                settings.frames,
                2.0,
                |s, v| s.features.gallery.emoji.frames = v,
            ))
            .child(
                Checkbox::new(settings.loop_ping_pong)
                    .label(i18n::display("dialog.gallery_icons.emoji_loop_pingpong"))
                    .on_toggle(|s: &mut State| {
                        let emoji = &mut s.features.gallery.emoji;
                        emoji.loop_ping_pong = !emoji.loop_ping_pong;
                    })
                    .build(k),
            );
    }
    out.child(
        row().child(
            Button::new(i18n::display("dialog.gallery_icons.create_animated_emoji"))
                .variant(ButtonVariant::Neutral)
                .on_press_tx(|s: &mut State, tx| {
                    if let Err(error) = tx.open_url("https://vrcemoji.com") {
                        s.ui.toasts.error(error.to_string());
                    }
                })
                .build(k)
                .key("emoji-create"),
        ),
    )
}
