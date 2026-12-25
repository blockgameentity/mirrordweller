#![cfg(any(windows, target_os = "linux"))]

mod actor;
mod command;
#[cfg(all(
    any(
        feature = "steamvr-overlay",
        feature = "openxr-overlay",
        feature = "wayvr-overlay"
    ),
    any(windows, target_os = "linux")
))]
pub mod gpu_renderer;
mod noop;
#[cfg(all(feature = "steamvr-overlay", any(windows, target_os = "linux")))]
mod openvr_backend;
#[cfg(all(feature = "steamvr-overlay", any(windows, target_os = "linux")))]
mod openvr_helpers;
#[cfg(all(feature = "openxr-overlay", any(windows, target_os = "linux")))]
mod openxr_backend;
#[cfg(all(
    any(feature = "steamvr-overlay", feature = "openxr-overlay"),
    any(windows, target_os = "linux")
))]
mod policy;
#[cfg(target_os = "linux")]
mod remote;
mod status;
mod types;
#[cfg(all(feature = "wayvr-overlay", target_os = "linux"))]
mod wayvr_backend;
#[cfg(all(feature = "wayvr-overlay", target_os = "linux"))]
pub mod wayvr_ipc;

pub use actor::{OverlayActorHandle, OverlayBackend, TickOutcome};
pub use command::{OverlayCommandError, OverlayServiceCommand};
pub use noop::NoopOverlayBackend;
#[cfg(all(feature = "steamvr-overlay", any(windows, target_os = "linux")))]
pub use openvr_backend::OpenVrOverlayBackend;
#[cfg(all(feature = "openxr-overlay", any(windows, target_os = "linux")))]
pub use openxr_backend::{probe_runtime as probe_openxr_runtime, OpenXrOverlayBackend};
#[cfg(target_os = "linux")]
pub use remote::{helper_asked, probe_openxr_in_helper, run_helper, OverlayHelperKind};
pub use status::{OverlayServicePhase, OverlayServiceStatus};
pub use types::{
    BackendStartError, BackendStartErrorReason, OverlayActivationButton, OverlayPlacement,
    OverlaySurfaceConfig, VrDeviceRole, VrDeviceSnapshot, VrDeviceStatus,
};
#[cfg(all(feature = "wayvr-overlay", target_os = "linux"))]
pub use wayvr_backend::{probe_runtime as probe_wayvr_runtime, WayVrOverlayBackend};
