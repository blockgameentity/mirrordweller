//! What the window remembers: where it was, staying on top and sidebar mode.

use std::cell::{Cell, RefCell};

use rune::{App, Tx, WindowHandle, WindowPlacement};
use serde::{Deserialize, Serialize};

use super::autohide;
use crate::backend::Host;
use crate::state::{Route, State};

const PLACEMENT_KEY: &str = "VRCX_0_RunePlacement";
const ON_TOP_KEY: &str = "VRCX_0_WindowAlwaysOnTop";
const MODE_KEY: &str = "VRCX_0_WindowDisplayMode";
const SIDEBAR_WIDTH_KEY: &str = "VRCX_0_SidebarWindowWidth";
const SIDEBAR_SIZE: (f32, f32) = (380.0, 820.0);
const FULL_SIZE: (f32, f32) = (1280.0, 800.0);
const MIN_HEIGHT: f32 = 240.0;

thread_local! {
    static HANDLE: RefCell<Option<WindowHandle>> = const { RefCell::new(None) };
    static LAST: Cell<Option<WindowPlacement>> = const { Cell::new(None) };
    /// The sidebar mode and always-on-top last applied, once there has been a look.
    static SIDEBAR: Cell<Option<bool>> = const { Cell::new(None) };
    static ON_TOP: Cell<Option<bool>> = const { Cell::new(None) };
    static SIDEBAR_WIDTH: Cell<Option<f32>> = const { Cell::new(None) };
    static BADGE: Cell<bool> = const { Cell::new(false) };
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Saved {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
    maximized: bool,
}

impl Saved {
    fn placement(&self) -> WindowPlacement {
        WindowPlacement {
            position: (self.x, self.y),
            content_position: (self.x, self.y),
            content_size: (self.width, self.height),
            scale: self.scale,
            maximized: self.maximized,
            ..WindowPlacement::default()
        }
    }

    fn of(placement: WindowPlacement) -> Self {
        // While maximized, keep the frame that restoring returns to.
        let ((x, y), (width, height)) = placement
            .restore
            .unwrap_or((placement.position, placement.content_size));
        Self {
            x,
            y,
            width,
            height,
            scale: placement.scale,
            maximized: placement.maximized,
        }
    }
}

/// Reopens the window where it was. Call before the window exists.
pub fn restore(app: App<State>, host: &Host) -> App<State> {
    let saved = host
        .storage_get(PLACEMENT_KEY)
        .and_then(|json| serde_json::from_str::<Saved>(&json).ok())
        .filter(|saved| saved.width > 0 && saved.height > 0);
    match saved {
        Some(saved) => app.window_placement(saved.placement()),
        None => app,
    }
}

/// The native window, once there is one.
#[cfg(any(windows, target_os = "macos"))]
pub fn handle() -> Option<WindowHandle> {
    HANDLE.with_borrow(Clone::clone)
}

pub fn attach(handle: &WindowHandle) {
    HANDLE.set(Some(handle.clone()));
    // A new native window starts without either.
    ON_TOP.set(None);
    set_badge(BADGE.get());
}

pub fn placed(s: &mut State, placement: WindowPlacement, _tx: &mut Tx) -> bool {
    if placement.minimized || placement.full_screen {
        return false;
    }
    if s.window_sidebar_mode {
        let width = (f64::from(placement.content_size.0) / placement.scale.max(0.1)) as f32;
        if (320.0..=600.0).contains(&width) {
            SIDEBAR_WIDTH.set(Some(width));
        }
    } else {
        LAST.set(Some(placement));
    }
    false
}

pub fn save(s: &State) {
    let Some(host) = s.backend.host() else {
        return;
    };
    let json = LAST.get().map(|placement| serde_json::to_string(&Saved::of(placement)));
    if let Some(Ok(json)) = json {
        host.storage_set(PLACEMENT_KEY.into(), json);
    }
    if let Some(width) = SIDEBAR_WIDTH.get() {
        host.storage_set(SIDEBAR_WIDTH_KEY.into(), width.round().to_string());
    }
}

pub fn toggle_sidebar(s: &mut State) {
    s.window_sidebar_mode = !s.window_sidebar_mode;
    super::app::poke();
}

/// Reads what was stored, once, before anything compares against it.
pub fn load(s: &mut State) {
    let Some(host) = s.backend.host() else {
        return;
    };
    s.window_always_on_top = host.storage_get(ON_TOP_KEY).as_deref() == Some("true");
}

/// Applies changes made to the state since the last look. True if it changed state.
pub fn sync(s: &mut State, tx: &mut Tx) -> bool {
    let Some(host) = s.backend.host().cloned() else {
        return false;
    };
    let on_top = s.window_always_on_top;
    let window = HANDLE.with_borrow(Clone::clone);
    if let (true, Some(window)) = (ON_TOP.get() != Some(on_top), window) {
        window.set_always_on_top(on_top);
        ON_TOP.set(Some(on_top));
        host.storage_set(ON_TOP_KEY.into(), on_top.to_string());
    }

    if !s.signed_in {
        // The sign-in page does not fit the sidebar window.
        if s.window_sidebar_mode && s.route == Route::Login {
            autohide::recover(s);
            s.window_sidebar_mode = false;
            SIDEBAR.set(None);
            tx.resize_window(FULL_SIZE);
            return true;
        }
        return false;
    }
    match SIDEBAR.get() {
        None => {
            let stored = host.storage_get(MODE_KEY).as_deref() == Some("sidebar");
            let enter = stored && !s.window_sidebar_mode;
            if enter {
                s.window_sidebar_mode = true;
                reshape(&host, true, tx);
            }
            SIDEBAR.set(Some(s.window_sidebar_mode));
            enter
        }
        Some(previous) if previous != s.window_sidebar_mode => {
            SIDEBAR.set(Some(s.window_sidebar_mode));
            autohide::recover(s);
            let mode = if s.window_sidebar_mode { "sidebar" } else { "normal" };
            host.storage_set(MODE_KEY.into(), mode.into());
            reshape(&host, s.window_sidebar_mode, tx);
            false
        }
        Some(_) => false,
    }
}

/// Resizes for the mode. The sidebar keeps the window's height and right edge, and
/// leaving it returns to the frame from before. Wayland places windows itself, and
/// reports no frame to return to.
fn reshape(host: &Host, sidebar: bool, tx: &mut Tx) {
    let normal = LAST.get().map(Saved::of);
    if sidebar && tx.window_maximized() {
        tx.toggle_maximized();
    }
    let (position, size) = frame(normal.as_ref(), sidebar, sidebar_width(host));
    tx.resize_window(size);
    if let (Some(position), Some(window)) = (position, HANDLE.with_borrow(Clone::clone)) {
        window.set_position(position);
    }
}

/// Where the window goes (physical) and how large it is (logical).
fn frame(normal: Option<&Saved>, sidebar: bool, width: f32) -> (Option<(i32, i32)>, (f32, f32)) {
    let Some(normal) = normal else {
        return (None, if sidebar { (width, SIDEBAR_SIZE.1) } else { FULL_SIZE });
    };
    let scale = normal.scale.max(0.1);
    let logical = |length: u32| (f64::from(length) / scale) as f32;
    if !sidebar {
        let size = (logical(normal.width), logical(normal.height));
        return (Some((normal.x, normal.y)), size);
    }
    let narrowed = (f64::from(width) * scale).round() as i64;
    let x = i64::from(normal.x) + i64::from(normal.width) - narrowed;
    let height = logical(normal.height).max(MIN_HEIGHT);
    (Some((x as i32, normal.y)), (width, height))
}

fn sidebar_width(host: &Host) -> f32 {
    let width = SIDEBAR_WIDTH.get().or_else(|| {
        host.storage_get(SIDEBAR_WIDTH_KEY)
            .and_then(|width| width.parse().ok())
    });
    width.map_or(SIDEBAR_SIZE.0, |width: f32| width.clamp(320.0, 600.0))
}

/// The unread dot on the Windows taskbar button.
pub fn set_badge(unseen: bool) {
    BADGE.set(unseen);
    #[cfg(windows)]
    if let Some(window) = HANDLE.with_borrow(Clone::clone) {
        use rune::raw_window_handle::RawWindowHandle;
        let _ = window.with_raw_handle(|handle| {
            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                vrcx_0_host_desktop::taskbar_overlay::set_taskbar_overlay_notification(
                    win32.hwnd.get(),
                    unseen,
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sidebar_keeps_the_right_edge_and_gives_the_frame_back() {
        let normal = Saved {
            x: 100,
            y: 50,
            width: 2000,
            height: 1200,
            scale: 2.0,
            maximized: false,
        };
        let (position, size) = frame(Some(&normal), true, 400.0);
        assert_eq!((position, size), (Some((1300, 50)), (400.0, 600.0)));
        let (position, size) = frame(Some(&normal), false, 400.0);
        assert_eq!((position, size), (Some((100, 50)), (1000.0, 600.0)));
        assert_eq!(frame(None, true, 400.0), (None, (400.0, SIDEBAR_SIZE.1)));
    }

    #[test]
    fn a_maximized_window_saves_the_frame_it_returns_to() {
        let saved = Saved::of(WindowPlacement {
            position: (0, 0),
            content_size: (1920, 1080),
            scale: 1.0,
            maximized: true,
            restore: Some(((100, 50), (1200, 800))),
            ..WindowPlacement::default()
        });
        assert_eq!((saved.x, saved.width, saved.maximized), (100, 1200, true));
        assert_eq!(saved.placement().content_size, (1200, 800));
    }
}
