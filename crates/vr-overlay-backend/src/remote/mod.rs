//! The VR overlay in a process of its own.
//!
//! The overlay brings its own Vulkan instance and VR runtime libraries. Sharing a process with
//! the window's renderer, starting them could crash inside the graphics driver and take the
//! window and tray icon along. So the app starts itself again as a helper that only runs the
//! overlay backend, and drives it over a socket. A helper that dies or hangs costs the overlay
//! until its next start, and nothing else.

mod helper;
#[cfg(test)]
mod tests;
mod wire;

use std::collections::HashMap;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use vrcx_0_vr_overlay::{OverlayScene, OverlaySurfaceId, RgbaFrame};

use self::wire::{BackendState, Outcome, Reply, Request, SentAtlas};
use crate::actor::{OverlayActorHandle, OverlayBackend, TickOutcome};
use crate::types::{BackendStartError, OverlaySurfaceConfig, VrDeviceSnapshot};

pub use self::helper::{helper_asked, run_helper};

// Each a little under what the actor's caller waits, so a hung helper is ended and reported
// before the caller gives up on the actor.
const START_TIMEOUT: Duration = Duration::from_secs(28);
const SURFACE_TIMEOUT: Duration = Duration::from_secs(9);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(4);
/// How long a helper that closed its socket may take to end, a core dump included.
const EXIT_POLLS: u32 = 50;
const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Which overlay backend a helper runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayHelperKind {
    WayVr,
    OpenXr,
    OpenVr,
}

impl OverlayHelperKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::WayVr => "wayvr",
            Self::OpenXr => "openxr",
            Self::OpenVr => "openvr",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        [Self::WayVr, Self::OpenXr, Self::OpenVr]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

impl OverlayActorHandle {
    /// Drives an overlay backend that runs in a helper process.
    pub fn spawn_in_helper(kind: OverlayHelperKind) -> Self {
        Self::spawn_with_backend(RemoteOverlayBackend::new(move || Helper::spawn(kind)))
    }
}

/// Asks in a helper whether the OpenXR runtime can show overlays: asking loads its library.
pub fn probe_openxr_in_helper() -> Result<(), String> {
    let mut backend = RemoteOverlayBackend::new(|| Helper::spawn(OverlayHelperKind::OpenXr));
    backend
        .launch_if_needed()
        .map_err(|error| error.to_string())?;
    let probed = backend.run(Request::Probe, REQUEST_TIMEOUT);
    backend.stop();
    probed
}

struct Helper {
    stream: UnixStream,
    /// Absent in tests, where the other end is a thread.
    child: Option<Child>,
}

impl Helper {
    fn spawn(kind: OverlayHelperKind) -> io::Result<Self> {
        let (stream, theirs) = UnixStream::pair()?;
        // The running program itself, also after an update has replaced its file.
        let child = Command::new("/proc/self/exe")
            .arg0("mirrordweller")
            .args([helper::FLAG, kind.name()])
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .spawn()?;
        Ok(Self {
            stream,
            child: Some(child),
        })
    }

    fn call(&mut self, request: &Request, timeout: Duration) -> io::Result<Reply> {
        self.stream.set_read_timeout(Some(timeout))?;
        self.stream.set_write_timeout(Some(timeout))?;
        wire::send(&mut self.stream, request)?;
        wire::receive(&mut self.stream)
    }

    /// Ends the helper and says how it ended. One that is ending already gets a moment, so
    /// that a crash is reported as one.
    fn end(mut self, ending: bool) -> String {
        drop(self.stream);
        let Some(mut child) = self.child.take() else {
            return "closed".to_string();
        };
        for _ in 0..if ending { EXIT_POLLS } else { 0 } {
            if let Ok(Some(status)) = child.try_wait() {
                return status.to_string();
            }
            thread::sleep(EXIT_POLL_INTERVAL);
        }
        let _ = child.kill();
        match child.wait() {
            Ok(status) => format!("killed, {status}"),
            Err(error) => error.to_string(),
        }
    }
}

type Launch = Box<dyn FnMut() -> io::Result<Helper> + Send>;

struct RemoteOverlayBackend {
    launch: Launch,
    helper: Option<Helper>,
    state: BackendState,
    atlases: HashMap<OverlaySurfaceId, SentAtlas>,
}

impl RemoteOverlayBackend {
    fn new(launch: impl FnMut() -> io::Result<Helper> + Send + 'static) -> Self {
        Self {
            launch: Box::new(launch),
            helper: None,
            state: BackendState::default(),
            atlases: HashMap::new(),
        }
    }

    fn launch_if_needed(&mut self) -> io::Result<()> {
        if self.helper.is_none() {
            self.helper = Some((self.launch)()?);
        }
        Ok(())
    }

    fn call(&mut self, request: Request, timeout: Duration) -> Result<Outcome, String> {
        let helper = self
            .helper
            .as_mut()
            .ok_or_else(|| "the VR overlay helper is not running".to_string())?;
        match helper.call(&request, timeout) {
            Ok(reply) => {
                self.state = reply.state;
                Ok(reply.outcome)
            }
            Err(error) => {
                let hung = matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                );
                let status = self.forget().map(|helper| helper.end(!hung));
                let status = status.unwrap_or_default();
                tracing::warn!(%error, %status, "the VR overlay helper ended");
                Err(format!("the VR overlay helper ended ({status}): {error}"))
            }
        }
    }

    fn run(&mut self, request: Request, timeout: Duration) -> Result<(), String> {
        match self.call(request, timeout)? {
            Outcome::Done(result) => result,
            other => Err(unexpected(&other)),
        }
    }

    fn forget(&mut self) -> Option<Helper> {
        self.state = BackendState::default();
        self.atlases.clear();
        self.helper.take()
    }
}

fn unexpected(outcome: &Outcome) -> String {
    format!("the VR overlay helper gave an unexpected answer: {outcome:?}")
}

impl OverlayBackend for RemoteOverlayBackend {
    fn needs_high_frequency_tick(&self) -> bool {
        self.state.high_frequency_tick
    }

    fn supports_scene(&self) -> bool {
        true
    }

    fn start(&mut self) -> Result<(), BackendStartError> {
        self.launch_if_needed().map_err(|error| {
            BackendStartError::transient(format!("the VR overlay helper did not start: {error}"))
        })?;
        match self.call(Request::Start, START_TIMEOUT) {
            Ok(Outcome::Started(result)) => result,
            Ok(other) => Err(BackendStartError::transient(unexpected(&other))),
            Err(error) => Err(BackendStartError::transient(error)),
        }
    }

    fn register_surface(&mut self, config: OverlaySurfaceConfig) -> Result<(), String> {
        self.run(Request::RegisterSurface(config), SURFACE_TIMEOUT)
    }

    fn unregister_surface(&mut self, surface_id: &OverlaySurfaceId) -> Result<(), String> {
        self.run(
            Request::UnregisterSurface(surface_id.clone()),
            SURFACE_TIMEOUT,
        )
    }

    fn update_frame(
        &mut self,
        surface_id: &OverlaySurfaceId,
        frame: RgbaFrame,
    ) -> Result<(), String> {
        let surface_id = surface_id.clone();
        self.run(Request::UpdateFrame { surface_id, frame }, REQUEST_TIMEOUT)
    }

    fn update_scene(
        &mut self,
        surface_id: &OverlaySurfaceId,
        scene: OverlayScene,
    ) -> Result<(), String> {
        let surface_id = surface_id.clone();
        let scene = self
            .atlases
            .entry(surface_id.clone())
            .or_default()
            .pack(scene);
        self.run(Request::UpdateScene { surface_id, scene }, REQUEST_TIMEOUT)
    }

    fn trigger_haptics(
        &mut self,
        intensity: f32,
        duration: f32,
        frequency: f32,
    ) -> Result<(), String> {
        let request = Request::TriggerHaptics {
            intensity,
            duration,
            frequency,
        };
        self.run(request, REQUEST_TIMEOUT)
    }

    fn show(&mut self, surface_id: &OverlaySurfaceId) -> Result<(), String> {
        self.run(Request::Show(surface_id.clone()), REQUEST_TIMEOUT)
    }

    fn hide(&mut self, surface_id: &OverlaySurfaceId) -> Result<(), String> {
        self.run(Request::Hide(surface_id.clone()), REQUEST_TIMEOUT)
    }

    fn set_alpha(&mut self, surface_id: &OverlaySurfaceId, alpha: f32) -> Result<(), String> {
        let surface_id = surface_id.clone();
        self.run(Request::SetAlpha { surface_id, alpha }, REQUEST_TIMEOUT)
    }

    fn visible_surface_ids(&self) -> Vec<OverlaySurfaceId> {
        self.state.visible_surfaces.clone()
    }

    fn hmd_user_present(&self) -> Option<bool> {
        self.state.hmd_user_present
    }

    fn snapshot_devices(&mut self) -> Result<Vec<VrDeviceSnapshot>, String> {
        match self.call(Request::SnapshotDevices, REQUEST_TIMEOUT)? {
            Outcome::Devices(result) => result,
            other => Err(unexpected(&other)),
        }
    }

    /// A lost helper counts as the runtime having quit: the overlay starts again later.
    fn tick(&mut self) -> TickOutcome {
        match self.call(Request::Tick, REQUEST_TIMEOUT) {
            Ok(Outcome::Ticked {
                runtime_quit: false,
            }) => TickOutcome::Continue,
            _ => TickOutcome::RuntimeQuit,
        }
    }

    fn stop(&mut self) {
        if self.helper.is_some() {
            // A failure ends the helper too, and is logged there.
            let _ = self.run(Request::Stop, REQUEST_TIMEOUT);
        }
        if let Some(helper) = self.forget() {
            helper.end(true);
        }
    }
}

impl Drop for RemoteOverlayBackend {
    fn drop(&mut self) {
        self.stop();
    }
}
