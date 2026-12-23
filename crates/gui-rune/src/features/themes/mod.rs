//! Themes: the scheme, the accent, community themes and the background picture.
//!
//! The interface has no CSS engine. From a theme it takes the colours it sets
//! ([`palette`]); the shell draws them through [`palette`].

mod actions;
mod background;
mod color;
mod community;
mod demo;
mod derive;
mod load;
mod local;
mod model;
mod palette;
mod preview;
mod view;
mod view_background;
mod view_community;
mod view_extra;
mod wire;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use rune::TextEdit;
use vrcx_0_application::profile::CommunityThemeManifest;

use super::Feature;
use crate::state::State;
use crate::store::Load;

pub use demo::{demo, demo_background};
#[cfg(test)]
pub use demo::demo_enabled;
/// Ends a local folder preview, as the tray's "disable theme" did in React.
pub use local::stop as stop_preview;
pub use palette::Palette;

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// The stored rows were asked for.
    started: bool,
    /// `system`, `light` or `dark`.
    mode: String,
    accent_override: bool,
    scrim: model::Scrim,
    decoration: String,
    community: Option<wire::Community>,
    background: Option<wire::Background>,
    background_busy: bool,
    picture: Option<preview::Local>,
    parsed: Option<derive::Parsed>,
    catalog: Vec<CommunityThemeManifest>,
    catalog_load: Load,
    downloads: HashMap<String, u64>,
    busy: bool,
    error: Option<String>,
    /// The `id@version` an update was already offered for.
    offered: Option<String>,
    tab: model::Tab,
    /// The source looked at while the built-in one is active.
    picked: Option<crate::themes::Source>,
    css: TextEdit,
    css_dirty: bool,
    css_open: bool,
    hex: TextEdit,
    hsv: Option<rune_kit::Hsv>,
    minutes: TextEdit,
    preview: Option<model::Preview>,
    folder: String,
    folder_open: bool,
    folder_busy: bool,
    folder_error: Option<String>,
    watching: bool,
    watch_generation: u64,
}

/// The colours a community theme, a tried-out folder or the user's own CSS
/// gives the window. `None` draws the built-in look. When it is `Some`, its
/// `dark` is the scheme to draw, and a `None` `accent` keeps `s.theme_color`.
#[must_use]
pub fn palette(s: &State) -> Option<Palette> {
    if s.theme_safe_mode {
        return None;
    }
    let slice = &s.features.themes;
    let dark = derive::forced_dark(slice).unwrap_or(s.dark);
    let parsed = slice.parsed.map(|parsed| parsed.get(dark));
    match parsed {
        Some(palette) => Some(palette),
        None => derive::forced_dark(slice).map(Palette::empty),
    }
}

/// The picture to draw behind the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backdrop {
    /// A web address, or a local file when `local`.
    pub source: String,
    pub local: bool,
    /// How much of the window colour lies over it, in percent.
    pub scrim: u8,
}

/// The background picture in use, if any.
#[must_use]
pub fn backdrop(s: &State) -> Option<Backdrop> {
    let slice = &s.features.themes;
    if !derive::background_active(slice) || slice.preview.is_some() {
        return None;
    }
    let scrim = match slice.scrim {
        model::Scrim::Subtle => 90,
        model::Scrim::Balanced => 80,
        model::Scrim::Clear => 68,
    };
    if !slice.decoration.is_empty() {
        return Some(Backdrop { source: slice.decoration.clone(), local: false, scrim });
    }
    let snapshot = slice.background.as_ref()?.snapshot.as_ref()?;
    match snapshot.image_path.as_ref().filter(|path| !path.is_empty()) {
        Some(path) => Some(Backdrop { source: path.clone(), local: true, scrim }),
        None => (!snapshot.image_url.is_empty())
            .then(|| Backdrop { source: snapshot.image_url.clone(), local: false, scrim }),
    }
}

pub static FEATURE: Feature = Feature {
    page: view::page,
    overlays: view::overlays,
    opened: actions::opened,
    on_event: actions::on_event,
    ..Feature::named("themes")
};

/// A background picture, a community theme or a tried-out folder sets light or
/// dark by itself, so the top bar offers no switch for it.
#[must_use]
pub fn sets_appearance(s: &State) -> bool {
    let slice = &s.features.themes;
    derive::background_active(slice) || slice.preview.is_some() || derive::community_enabled(slice)
}

/// Whether the background picture is one of several of the user's own, which
/// [`next_background`] steps through.
#[must_use]
pub fn background_rotates(s: &State) -> bool {
    let background = s.features.themes.background.as_ref();
    background.is_some_and(|b| {
        b.enabled
            && b.mode == "custom"
            && b.custom_source.as_ref().is_some_and(|source| {
                match b.snapshot.as_ref().and_then(|it| it.image_count) {
                    Some(count) => count > 1,
                    None => source.kind == "folder" || source.paths.len() > 1,
                }
            })
    })
}

pub fn next_background(s: &mut State) {
    background::refresh(s);
}

/// Whether light or dark is the system's to choose: the mode is System and
/// nothing else sets the appearance.
#[must_use]
pub fn follows_system(s: &State) -> bool {
    s.features.themes.mode == "system" && !sets_appearance(s)
}

/// Records a mode picked outside the themes page, so that it stops following
/// the system.
pub fn chose_mode(s: &mut State, mode: &str) {
    mode.clone_into(&mut s.features.themes.mode);
}
