//! The helper's side: one overlay backend, driven by requests from the app.

use std::collections::HashMap;
use std::io;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use vrcx_0_vr_overlay::OverlaySurfaceId;

use super::wire::{self, BackendState, Outcome, ReceivedAtlas, Reply, Request};
use super::OverlayHelperKind;
use crate::actor::{OverlayBackend, TickOutcome};

pub(super) const FLAG: &str = "--vr-overlay-helper";

/// Whether this process was started to be the overlay helper instead of the app.
pub fn helper_asked() -> bool {
    std::env::args().nth(1).as_deref() == Some(FLAG)
}

/// Runs the helper until the app closes the socket, which it also does by ending.
pub fn run_helper() {
    let name = std::env::args().nth(2).unwrap_or_default();
    let Some((mut backend, probe)) = OverlayHelperKind::from_name(&name).and_then(backend) else {
        tracing::warn!(%name, "this build has no such VR overlay backend");
        return;
    };
    // The app passes its end of a socket pair as standard input.
    let stream = io::stdin().as_fd().try_clone_to_owned();
    let served = stream.and_then(|fd| serve(UnixStream::from(fd), &mut *backend, probe));
    if let Err(error) = served {
        tracing::warn!(%error, "the VR overlay helper lost the app");
    }
}

type Probe = fn() -> Result<(), String>;

fn backend(kind: OverlayHelperKind) -> Option<(Box<dyn OverlayBackend>, Probe)> {
    match kind {
        #[cfg(feature = "wayvr-overlay")]
        OverlayHelperKind::WayVr => Some((
            Box::new(crate::WayVrOverlayBackend::new()),
            crate::probe_wayvr_runtime,
        )),
        #[cfg(feature = "openxr-overlay")]
        OverlayHelperKind::OpenXr => Some((
            Box::new(crate::OpenXrOverlayBackend::new()),
            crate::probe_openxr_runtime,
        )),
        #[cfg(feature = "steamvr-overlay")]
        OverlayHelperKind::OpenVr => {
            Some((Box::new(crate::OpenVrOverlayBackend::new()), || Ok(())))
        }
        #[allow(unreachable_patterns)]
        _ => None,
    }
}

/// Answers requests in order. Ends after a stop, or when the app is gone.
pub(super) fn serve(
    mut stream: UnixStream,
    backend: &mut dyn OverlayBackend,
    probe: Probe,
) -> io::Result<()> {
    let mut atlases = HashMap::<OverlaySurfaceId, ReceivedAtlas>::new();
    loop {
        let request = match wire::receive::<Request>(&mut stream) {
            Ok(request) => request,
            Err(error) => {
                backend.stop();
                return match error.kind() {
                    io::ErrorKind::UnexpectedEof => Ok(()),
                    _ => Err(error),
                };
            }
        };
        let stopping = matches!(request, Request::Stop);
        let outcome = answer(backend, probe, &mut atlases, request);
        let reply = Reply {
            outcome,
            state: BackendState {
                high_frequency_tick: backend.needs_high_frequency_tick(),
                visible_surfaces: backend.visible_surface_ids(),
                hmd_user_present: backend.hmd_user_present(),
            },
        };
        let sent = wire::send(&mut stream, &reply);
        if stopping {
            return Ok(());
        }
        if let Err(error) = sent {
            backend.stop();
            return Err(error);
        }
    }
}

fn answer(
    backend: &mut dyn OverlayBackend,
    probe: Probe,
    atlases: &mut HashMap<OverlaySurfaceId, ReceivedAtlas>,
    request: Request,
) -> Outcome {
    Outcome::Done(match request {
        Request::Start => return Outcome::Started(backend.start()),
        Request::SnapshotDevices => return Outcome::Devices(backend.snapshot_devices()),
        Request::Tick => {
            return Outcome::Ticked {
                runtime_quit: backend.tick() == TickOutcome::RuntimeQuit,
            }
        }
        Request::Probe => probe(),
        Request::RegisterSurface(config) => backend.register_surface(config),
        Request::UnregisterSurface(surface_id) => backend.unregister_surface(&surface_id),
        Request::UpdateFrame { surface_id, frame } => backend.update_frame(&surface_id, frame),
        Request::UpdateScene { surface_id, scene } => atlases
            .entry(surface_id.clone())
            .or_default()
            .unpack(scene)
            .and_then(|scene| backend.update_scene(&surface_id, scene)),
        Request::TriggerHaptics {
            intensity,
            duration,
            frequency,
        } => backend.trigger_haptics(intensity, duration, frequency),
        Request::Show(surface_id) => backend.show(&surface_id),
        Request::Hide(surface_id) => backend.hide(&surface_id),
        Request::SetAlpha { surface_id, alpha } => backend.set_alpha(&surface_id, alpha),
        Request::Stop => {
            backend.stop();
            Ok(())
        }
    })
}
