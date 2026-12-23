//! Emoji upload settings, read from file names and turned into the request.

use serde_json::{Value, json};

use crate::emojianimations::styles;
use crate::inventory::EmojiSettings;

/// The listed spelling of a style, else `Stop`.
pub fn style(raw: &str) -> &'static str {
    styles().into_iter().find(|style| style.eq_ignore_ascii_case(raw.trim())).unwrap_or("Stop")
}

/// The style as shown under an emoji. `Stop` holds still, so it says nothing.
pub fn style_label(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("stop") {
        return None;
    }
    let Some(name) = styles().into_iter().find(|style| style.eq_ignore_ascii_case(raw)) else {
        return Some(raw.to_owned());
    };
    Some(crate::i18n::t(&format!("ui.gallery.emoji_style.{}", name.to_ascii_lowercase()), name))
}

/// Reads `{style}animationStyle_{n}frames_{n}fps_{kind}loopStyle` file names.
pub fn from_name(file_name: &str, current: &EmojiSettings) -> EmojiSettings {
    let mut next = current.clone();
    let stem = match file_name.rfind('.') {
        Some(at) if at > 0 => &file_name[..at],
        _ => file_name,
    };
    for part in stem.split('_') {
        if let Some(name) = part.strip_suffix("animationStyle") {
            next.is_animated = false;
            next.animation_style = style(name).to_owned();
        } else if let Some(Ok(frames)) = part.strip_suffix("frames").map(str::parse::<i64>) {
            next.is_animated = true;
            next.frames = if frames == 0 { 4 } else { frames.clamp(2, 64) as u32 };
        } else if let Some(Ok(fps)) = part.strip_suffix("fps").map(str::parse::<i64>) {
            next.fps = if fps == 0 { 15 } else { fps.clamp(1, 64) as u32 };
        } else if let Some(kind) = part.strip_suffix("loopStyle") {
            next.loop_ping_pong = kind.eq_ignore_ascii_case("pingpong");
        }
    }
    next
}

pub fn params(settings: &EmojiSettings) -> Value {
    let mut out = json!({
        "tag": if settings.is_animated { "emojianimated" } else { "emoji" },
        "animationStyle": style(&settings.animation_style).to_lowercase(),
        "maskTag": "square",
    });
    if settings.is_animated {
        out["frames"] = json!(settings.frames.clamp(2, 64));
        out["framesOverTime"] = json!(settings.fps.clamp(1, 64));
        if settings.loop_ping_pong {
            out["loopStyle"] = json!("pingpong");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_style_is_sent_as_the_runtime_spells_it() {
        for name in styles() {
            let settings = EmojiSettings { animation_style: name.to_owned(), ..Default::default() };
            let parsed: Result<vrcx_0_contracts::vrchat_requests::EmojiUploadParams, _> =
                serde_json::from_value(params(&settings));
            assert!(parsed.is_ok(), "{name}");
        }
    }

    #[test]
    fn a_file_name_fills_the_settings() {
        let read = from_name("x_bouncyanimationStyle_8frames_20fps_pingpongloopStyle.png", &Default::default());
        assert!(read.is_animated && read.loop_ping_pong);
        assert_eq!((read.frames, read.fps), (8, 20));
    }
}
