mod avatar_cache;
mod config;
pub mod desktop_widget;
mod eligibility;
mod localization;
mod manager;

mod runtime;
mod service;
mod services;
pub mod surfaces;
mod test_preview;
mod tracker_watch;

pub use eligibility::{VrOverlayEligibility, WristOverlayStartMode};
pub use manager::VrOverlayManager;
pub use runtime::{
    VrOverlayActivitySink, VrOverlayRuntime, VrOverlayRuntimeSnapshot,
    VR_OVERLAY_ENABLED_CONFIG_KEY,
};
pub use service::{
    HostVrOverlayService, OverlayBackendPreference, OverlayServiceStartError,
    OverlayServiceStartErrorReason, VrOverlayServiceControl,
};
#[cfg(target_os = "linux")]
pub use vrcx_0_vr_overlay_backend::{helper_asked, run_helper};
pub use services::VrOverlayRuntimeServices;
pub use surfaces::wrist::{
    build_wrist_surface_model, WristOverlayFrameInput, WristOverlayRenderOptions,
    WristOverlaySizePreset, WristRuntimeFooter, WristRuntimeNowPlaying,
};
