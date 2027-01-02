use std::sync::{Arc, Mutex};

use vrcx_0_vr_overlay::{AtlasRegion, GlyphAtlasSnapshot, OverlaySize};

use super::*;

#[derive(Default)]
struct Seen {
    scenes: Vec<OverlayScene>,
    stops: usize,
}

struct FakeBackend {
    seen: Arc<Mutex<Seen>>,
    start: Result<(), BackendStartError>,
}

impl OverlayBackend for FakeBackend {
    fn needs_high_frequency_tick(&self) -> bool {
        true
    }
    fn start(&mut self) -> Result<(), BackendStartError> {
        self.start.clone()
    }
    fn register_surface(&mut self, _config: OverlaySurfaceConfig) -> Result<(), String> {
        Ok(())
    }
    fn update_frame(&mut self, _id: &OverlaySurfaceId, _frame: RgbaFrame) -> Result<(), String> {
        Err("no frames here".to_string())
    }
    fn update_scene(&mut self, _id: &OverlaySurfaceId, scene: OverlayScene) -> Result<(), String> {
        self.seen.lock().unwrap().scenes.push(scene);
        Ok(())
    }
    fn show(&mut self, _id: &OverlaySurfaceId) -> Result<(), String> {
        Ok(())
    }
    fn hide(&mut self, _id: &OverlaySurfaceId) -> Result<(), String> {
        Ok(())
    }
    fn visible_surface_ids(&self) -> Vec<OverlaySurfaceId> {
        vec![id()]
    }
    fn hmd_user_present(&self) -> Option<bool> {
        Some(true)
    }
    fn snapshot_devices(&mut self) -> Result<Vec<VrDeviceSnapshot>, String> {
        Ok(Vec::new())
    }
    fn stop(&mut self) {
        self.seen.lock().unwrap().stops += 1;
    }
}

fn id() -> OverlaySurfaceId {
    OverlaySurfaceId::new("wrist")
}

fn remote(start: Result<(), BackendStartError>) -> (RemoteOverlayBackend, Arc<Mutex<Seen>>) {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let theirs = Arc::clone(&seen);
    let backend = RemoteOverlayBackend::new(move || {
        let (stream, other) = UnixStream::pair()?;
        let mut fake = FakeBackend {
            seen: Arc::clone(&theirs),
            start: start.clone(),
        };
        thread::spawn(move || helper::serve(other, &mut fake, || Ok(())));
        Ok(Helper {
            stream,
            child: None,
        })
    });
    (backend, seen)
}

fn region(x: u32) -> AtlasRegion {
    AtlasRegion {
        x,
        y: 0,
        width: 1,
        height: 1,
        data: Arc::from([x as u8]),
    }
}

fn scene(generation: u64, glyphs: u32) -> OverlayScene {
    let mut scene = OverlayScene::empty(OverlaySize::new(4, 4));
    scene.atlas = GlyphAtlasSnapshot {
        generation,
        alpha_regions: Arc::new((0..glyphs).map(region).collect()),
        ..scene.atlas
    };
    scene
}

#[test]
fn answers_and_state_come_back() {
    let (mut backend, seen) = remote(Ok(()));
    assert_eq!(backend.start(), Ok(()));
    assert!(backend.needs_high_frequency_tick());
    assert_eq!(backend.hmd_user_present(), Some(true));
    assert_eq!(backend.visible_surface_ids(), vec![id()]);
    assert_eq!(
        backend.update_frame(&id(), RgbaFrame::new(OverlaySize::new(1, 1), vec![0; 4])),
        Err("no frames here".to_string())
    );
    assert_eq!(backend.tick(), TickOutcome::Continue);
    backend.stop();
    assert_eq!(seen.lock().unwrap().stops, 1);
    assert_eq!(backend.hmd_user_present(), None);
}

#[test]
fn scenes_arrive_whole_though_glyphs_are_sent_once() {
    let (mut backend, seen) = remote(Ok(()));
    backend.start().unwrap();
    let scenes = [
        scene(1, 2),
        scene(1, 5),
        scene(1, 5),
        scene(2, 1),
        scene(2, 3),
    ];
    for scene in &scenes {
        backend.update_scene(&id(), scene.clone()).unwrap();
    }
    assert_eq!(seen.lock().unwrap().scenes, scenes);
}

#[test]
fn the_reason_a_start_failed_is_kept() {
    let refused = BackendStartError::runtime_unavailable("no headset");
    let (mut backend, _seen) = remote(Err(refused.clone()));
    assert_eq!(backend.start(), Err(refused));
}

#[test]
fn a_crashed_helper_only_ends_the_overlay() {
    let mut backend = RemoteOverlayBackend::new(|| {
        let (stream, theirs) = UnixStream::pair()?;
        let child = Command::new("sh")
            .args(["-c", "kill -SEGV $$"])
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .spawn()?;
        Ok(Helper {
            stream,
            child: Some(child),
        })
    });
    let error = backend.start().unwrap_err();
    assert!(error.message.contains("signal: 11"), "{}", error.message);
    assert_eq!(backend.tick(), TickOutcome::RuntimeQuit);
    assert!(backend.show(&id()).is_err());
    // The next start gets a new helper.
    assert!(backend.start().unwrap_err().message.contains("signal: 11"));
}

#[test]
fn a_hung_helper_is_ended() {
    let mut backend = RemoteOverlayBackend::new(|| {
        let (stream, theirs) = UnixStream::pair()?;
        let child = Command::new("sleep")
            .arg("600")
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .spawn()?;
        Ok(Helper {
            stream,
            child: Some(child),
        })
    });
    backend.launch_if_needed().unwrap();
    let error = backend
        .call(Request::Tick, Duration::from_millis(50))
        .unwrap_err();
    assert!(error.contains("killed"), "{error}");
    assert!(backend.helper.is_none());
}
