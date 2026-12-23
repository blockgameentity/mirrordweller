use super::*;

/// `sanitizeGalleryGridDensity`.
#[must_use]
pub fn sanitize_density(value: Option<&str>) -> Density {
    match value.map(str::trim) {
        Some("standard") => Density::Standard,
        Some("compact") => Density::Compact,
        Some("dense") => Density::Dense,
        _ => DEFAULT_DENSITY,
    }
}

/// `EmojiUploadSettings`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiSettings {
    pub is_animated: bool,
    pub animation_style: String,
    pub fps: u32,
    pub frames: u32,
    pub loop_ping_pong: bool,
}

impl Default for EmojiSettings {
    fn default() -> Self {
        Self {
            is_animated: false,
            animation_style: "Stop".to_owned(),
            fps: 15,
            frames: 4,
            loop_ping_pong: false,
        }
    }
}

#[cfg(test)]
#[path = "inventory_tests.rs"]
mod tests;
