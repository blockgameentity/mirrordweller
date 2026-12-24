mod canvas;
pub mod desktop_widget;
pub mod hmd;
pub mod scene;
pub mod wrist;

#[cfg(test)]
mod desktop_widget_tests;
#[cfg(test)]
mod tests;

pub use desktop_widget::DesktopWidgetHost;
pub use hmd::{build_hmd_scene, HmdRenderer};
pub use scene::{
    rasterize_scene, AtlasRegion, DrawQuad, GlyphAtlas, GlyphAtlasSnapshot, GlyphEntry, GlyphKey,
    OverlayScene, QuadKind, SceneRect,
};
pub use wrist::{build_wrist_scene, WristRenderer};
