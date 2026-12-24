use std::time::Duration;

use thiserror::Error;
use vrcx_0_vr_overlay::{OverlayScene, OverlaySurfaceId, RgbaFrame};

use super::types::OverlaySurfaceConfig;

#[derive(Debug)]
pub enum OverlayServiceCommand {
    Start,
    RegisterSurface(OverlaySurfaceConfig),
    RegisterOptionalSurface(OverlaySurfaceConfig),
    UnregisterSurface(OverlaySurfaceId),
    UpdateFrame {
        surface_id: OverlaySurfaceId,
        frame: RgbaFrame,
    },
    UpdateScene {
        surface_id: OverlaySurfaceId,
        scene: OverlayScene,
    },
    TriggerHaptics {
        intensity: f32,
        duration: f32,
        frequency: f32,
    },
    Show(OverlaySurfaceId),
    Hide(OverlaySurfaceId),
    SetAlpha {
        surface_id: OverlaySurfaceId,
        alpha: f32,
    },
    Stop,
}

#[derive(Debug, Error)]
pub enum OverlayCommandError {
    #[error("overlay actor has stopped")]
    Stopped,
    #[error("invalid RGBA frame length: expected {expected} bytes, got {actual}")]
    InvalidFrameLength { expected: usize, actual: usize },
    #[error("RGBA frame dimensions are too large")]
    InvalidFrameDimensions,
    #[error("overlay backend error: {0}")]
    Backend(String),
    #[error("overlay backend is waiting for the VR runtime: {0}")]
    BackendUnavailable(String),
    #[error("overlay backend is unsupported by the current VR runtime: {0}")]
    BackendUnsupported(String),
    #[error("overlay command timed out after {waited:?}: {command}")]
    Timeout {
        command: &'static str,
        waited: Duration,
    },
}
