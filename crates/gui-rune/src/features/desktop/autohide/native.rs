//! The real window behind [`Desk`].

use std::time::Instant;

use vrcx_0_runtime_host_desktop::sidebar_auto_hide::{Point, Rect, Screen};

use super::{Conditions, Desk};
use crate::state::State;

#[cfg(any(windows, target_os = "macos"))]
use vrcx_0_host_desktop::{sidebar_native, sidebar_window};

pub(super) struct Window {
    #[cfg(any(windows, target_os = "macos"))]
    handle: isize,
    #[cfg(any(windows, target_os = "macos"))]
    visible: bool,
    #[cfg(any(windows, target_os = "macos"))]
    minimized: bool,
    #[cfg(any(windows, target_os = "macos"))]
    maximized: bool,
}

#[cfg(any(windows, target_os = "macos"))]
thread_local! {
    static NOTIFICATIONS: std::cell::RefCell<sidebar_window::NotificationStateCache> =
        std::cell::RefCell::default();
}

/// The window as it is now, when there is one.
#[cfg(any(windows, target_os = "macos"))]
pub(super) fn desk(s: &State) -> Option<Window> {
    use rune::raw_window_handle::RawWindowHandle;
    let host = s.backend.host()?;
    let window = crate::features::desktop::window::handle()?;
    let handle = window
        .with_raw_handle(|handle| match handle.as_raw() {
            #[cfg(windows)]
            RawWindowHandle::Win32(win32) => Some(win32.hwnd.get()),
            #[cfg(target_os = "macos")]
            RawWindowHandle::AppKit(appkit) => {
                sidebar_native::window_of_view(appkit.ns_view.as_ptr() as isize)
            }
            _ => None,
        })
        .ok()
        .flatten()?;
    let placement = window.placement();
    Some(Window {
        handle,
        visible: host.app().is_visible(),
        minimized: placement.is_some_and(|placement| placement.minimized),
        maximized: placement.is_some_and(|placement| placement.maximized || placement.full_screen),
    })
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(super) fn desk(_s: &State) -> Option<Window> {
    None
}

pub(super) fn reduced_motion() -> bool {
    #[cfg(any(windows, target_os = "macos"))]
    return sidebar_native::reduced_motion();
    #[cfg(not(any(windows, target_os = "macos")))]
    false
}

#[cfg(windows)]
impl Desk for Window {
    fn geometry(&mut self) -> Result<(Rect, Vec<Screen>), String> {
        sidebar_native::geometry(self.handle)
    }

    fn pointer(&mut self) -> Option<Point> {
        sidebar_native::pointer()
    }

    fn conditions(&mut self, verify_reveal: bool, now: Instant) -> Result<Conditions, String> {
        let interaction = NOTIFICATIONS.with_borrow_mut(|cache| {
            sidebar_window::interaction(self.handle, cache, verify_reveal, now)
        });
        Ok(Conditions {
            pointer_down: interaction.pointer_down,
            blocked: interaction.blocked || sidebar_native::text_input_focused(self.handle),
            reveal_allowed: interaction.reveal_allowed,
            visible: self.visible,
            minimized: self.minimized,
            maximized: self.maximized,
        })
    }

    fn place(&mut self, point: Point, raise: bool) -> Result<(), String> {
        sidebar_window::place_window(self.handle, point, raise)
    }

    fn taskbar_button(&mut self, shown: bool) -> Result<(), String> {
        sidebar_window::set_taskbar_button(self.handle, shown)
    }
}

#[cfg(target_os = "macos")]
impl Desk for Window {
    fn geometry(&mut self) -> Result<(Rect, Vec<Screen>), String> {
        sidebar_window::logical_geometry(self.handle)
            .map(|geometry| (geometry.rect, geometry.screens))
    }

    fn pointer(&mut self) -> Option<Point> {
        sidebar_window::logical_pointer().ok()
    }

    fn conditions(&mut self, verify_reveal: bool, now: Instant) -> Result<Conditions, String> {
        let interaction = NOTIFICATIONS.with_borrow_mut(|cache| {
            sidebar_window::interaction(self.handle, cache, verify_reveal, now)
        });
        Ok(Conditions {
            pointer_down: interaction.pointer_down,
            blocked: interaction.blocked,
            reveal_allowed: interaction.reveal_allowed,
            visible: self.visible,
            minimized: self.minimized,
            maximized: self.maximized,
        })
    }

    fn place(&mut self, point: Point, raise: bool) -> Result<(), String> {
        sidebar_window::place_window(self.handle, point, raise)
    }

    fn taskbar_button(&mut self, shown: bool) -> Result<(), String> {
        sidebar_window::set_taskbar_button(self.handle, shown)
    }
}

/// Never constructed here: `desk` answers `None`.
#[cfg(not(any(windows, target_os = "macos")))]
impl Desk for Window {
    fn geometry(&mut self) -> Result<(Rect, Vec<Screen>), String> {
        Err("Sidebar auto-hide is not supported here.".into())
    }

    fn pointer(&mut self) -> Option<Point> {
        None
    }

    fn conditions(&mut self, _: bool, _: Instant) -> Result<Conditions, String> {
        Err("Sidebar auto-hide is not supported here.".into())
    }

    fn place(&mut self, _: Point, _: bool) -> Result<(), String> {
        self.geometry().map(drop)
    }

    fn taskbar_button(&mut self, _: bool) -> Result<(), String> {
        self.geometry().map(drop)
    }
}
