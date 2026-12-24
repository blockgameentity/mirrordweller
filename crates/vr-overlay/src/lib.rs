pub mod model;
pub mod render;
pub mod surfaces;

pub use model::{
    Color, DeviceChip, DeviceRole, DeviceStatus, FeedAccent, FeedKind, FeedLine, FeedRelation,
    FeedSeverity, FeedStatusDot, OverlayFooter, OverlayNowPlaying, OverlaySize, OverlaySurfaceId,
    RgbaFrame, MAIN_SURFACE_ID,
};
pub use render::{
    build_hmd_scene, build_wrist_scene, rasterize_scene, AtlasRegion, DesktopWidgetHost, DrawQuad,
    GlyphAtlas, GlyphAtlasSnapshot, GlyphEntry, GlyphKey, HmdRenderer, OverlayScene, QuadKind,
    SceneRect, WristRenderer,
};
pub use surfaces::desktop_widget::{
    DesktopWidgetAction, DesktopWidgetRow, DesktopWidgetSurfaceModel,
};
pub use surfaces::main::{AvatarBitmap, MainSurfaceModel, ToastCard};
pub use surfaces::wrist::WristSurfaceModel;
