//! What follows from the slice: who controls the look, and the parsed colours.

use super::palette::{self, Palette};
use super::Slice;
use crate::themes::Source;

pub fn community_enabled(slice: &Slice) -> bool {
    slice.community.as_ref().is_some_and(|c| c.enabled)
}

pub fn background_active(slice: &Slice) -> bool {
    !slice.decoration.is_empty() || slice.background.as_ref().is_some_and(|b| b.enabled)
}

/// Which of the three looks is in use.
pub fn active_source(slice: &Slice) -> Source {
    crate::themes::active_theme_source(
        background_active(slice),
        community_enabled(slice),
        slice.preview.is_some(),
    )
}

/// The installed theme that is switched on.
pub fn active_theme(slice: &Slice) -> Option<&super::wire::Installed> {
    slice.community.as_ref().filter(|c| c.enabled)?.installed_theme.as_ref()
}

/// The scheme a preview or an enabled theme asks for. A background picture
/// keeps community layers off.
pub fn forced_dark(slice: &Slice) -> Option<bool> {
    if let Some(preview) = &slice.preview {
        return Some(preview.dark_mode);
    }
    if background_active(slice) {
        return None;
    }
    active_theme(slice).map(|theme| theme.dark_mode)
}

/// Whether the theme brings its own accent (before the user's override).
pub fn theme_controls_accent(slice: &Slice) -> bool {
    match &slice.preview {
        Some(preview) => !preview.accent_mode,
        None => active_theme(slice).is_some_and(|theme| !theme.accent_mode),
    }
}

/// The parsed colours for the dark and the light scheme.
#[derive(Debug, Clone, Copy)]
pub struct Parsed {
    dark: Palette,
    light: Palette,
}

impl Parsed {
    pub fn get(&self, dark: bool) -> Palette {
        if dark { self.dark } else { self.light }
    }
}

/// Parses the style sheets in use again. Call after any change to them.
pub fn rebuild(slice: &mut Slice) {
    let suppressed = background_active(slice) && slice.preview.is_none();
    let mut theme = Vec::new();
    let mut own = Vec::new();
    if !suppressed {
        if let Some(c) = &slice.community {
            if c.enabled {
                theme.push(c.installed_css_snapshot.as_str());
            }
            if c.override_css_enabled {
                own.push(c.override_css.as_str());
            }
        }
        if let Some(preview) = &slice.preview {
            theme.push(preview.css.as_str());
        }
    }
    let theme_accent = theme_controls_accent(slice) && !slice.accent_override;
    let one = |dark: bool| {
        let sheets: Vec<&str> = theme.iter().chain(&own).copied().collect();
        let mut palette = palette::read(&sheets, dark);
        if !theme_accent {
            let mine = palette::read(&own, dark);
            palette.accent = mine.accent;
            palette.accent_foreground = mine.accent_foreground;
        }
        palette
    };
    let parsed = (!theme.is_empty() || !own.is_empty())
        .then(|| Parsed { dark: one(true), light: one(false) });
    slice.parsed = parsed;
}
