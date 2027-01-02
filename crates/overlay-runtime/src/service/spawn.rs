//! Choosing and starting the overlay backend. On Linux each runs in a helper process, see
//! [`OverlayActorHandle::spawn_in_helper`].

use vrcx_0_vr_overlay_backend::OverlayActorHandle;
#[cfg(target_os = "linux")]
use vrcx_0_vr_overlay_backend::OverlayHelperKind;

use super::{OverlayBackendKind, OverlayBackendPreference};

type Spawned = (OverlayActorHandle, &'static str);

pub(super) fn spawn_overlay_actor(
    kind: OverlayBackendKind,
    preference: OverlayBackendPreference,
) -> Spawned {
    match kind {
        OverlayBackendKind::Noop => (OverlayActorHandle::spawn_noop(), "noop"),
        OverlayBackendKind::Auto => spawn_auto_overlay_actor(preference),
    }
}

fn spawn_auto_overlay_actor(preference: OverlayBackendPreference) -> Spawned {
    let spawned = match preference {
        OverlayBackendPreference::OpenVr => spawn_openvr_actor(),
        OverlayBackendPreference::OpenXr => spawn_openxr_actor(),
        OverlayBackendPreference::WayVr => spawn_wayvr_actor(),
        OverlayBackendPreference::Auto => {
            if cfg!(target_os = "linux") && wayvr_runtime_supported() {
                spawn_wayvr_actor()
            } else {
                let openxr_supported = openxr_runtime_supported();
                if cfg!(target_os = "linux") && openxr_supported {
                    spawn_openxr_actor()
                } else {
                    spawn_openvr_actor()
                        .or_else(|| openxr_supported.then(spawn_openxr_actor).flatten())
                }
            }
        }
    };
    spawned.unwrap_or_else(|| {
        tracing::warn!(
            preference = ?preference,
            "no VR overlay backend is available in this build; using noop backend"
        );
        (OverlayActorHandle::spawn_noop(), "noop")
    })
}

#[cfg(target_os = "linux")]
fn in_helper(kind: OverlayHelperKind) -> Option<Spawned> {
    Some((OverlayActorHandle::spawn_in_helper(kind), kind.name()))
}

fn spawn_wayvr_actor() -> Option<Spawned> {
    #[cfg(target_os = "linux")]
    {
        in_helper(OverlayHelperKind::WayVr)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

fn wayvr_runtime_supported() -> bool {
    #[cfg(target_os = "linux")]
    {
        supported("WayVR", vrcx_0_vr_overlay_backend::probe_wayvr_runtime())
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

fn spawn_openvr_actor() -> Option<Spawned> {
    #[cfg(all(feature = "steamvr-overlay", target_os = "linux"))]
    {
        in_helper(OverlayHelperKind::OpenVr)
    }
    #[cfg(all(feature = "steamvr-overlay", windows))]
    {
        Some((OverlayActorHandle::spawn_openvr(), "openvr"))
    }
    #[cfg(not(all(feature = "steamvr-overlay", any(windows, target_os = "linux"))))]
    {
        None
    }
}

fn spawn_openxr_actor() -> Option<Spawned> {
    #[cfg(all(feature = "openxr-overlay", target_os = "linux"))]
    {
        in_helper(OverlayHelperKind::OpenXr)
    }
    #[cfg(all(feature = "openxr-overlay", windows))]
    {
        Some((OverlayActorHandle::spawn_openxr(), "openxr"))
    }
    #[cfg(not(all(feature = "openxr-overlay", any(windows, target_os = "linux"))))]
    {
        None
    }
}

fn openxr_runtime_supported() -> bool {
    #[cfg(all(feature = "openxr-overlay", target_os = "linux"))]
    {
        supported(
            "OpenXR",
            vrcx_0_vr_overlay_backend::probe_openxr_in_helper(),
        )
    }
    #[cfg(all(feature = "openxr-overlay", windows))]
    {
        supported("OpenXR", vrcx_0_vr_overlay_backend::probe_openxr_runtime())
    }
    #[cfg(not(all(feature = "openxr-overlay", any(windows, target_os = "linux"))))]
    {
        false
    }
}

#[cfg(any(target_os = "linux", all(feature = "openxr-overlay", windows)))]
fn supported(runtime: &str, probed: Result<(), String>) -> bool {
    probed
        .inspect_err(|error| tracing::debug!(%error, runtime, "VR overlay runtime probe failed"))
        .is_ok()
}
