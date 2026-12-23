//! What sidebar auto-hide has to ask the system where the window library does not
//! say: the pointer, the screens with their work areas, and a few window facts.

#[cfg(windows)]
pub use win::{geometry, pointer, reduced_motion, text_input_focused};

#[cfg(target_os = "macos")]
pub use mac::{reduced_motion, window_of_view};

#[cfg(windows)]
mod win {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::Input::Ime::{ImmGetContext, ImmReleaseContext};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowRect, SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };

    use crate::sidebar_window::{Point, Rect, Screen};

    fn rect(rect: RECT) -> Rect {
        Rect {
            x: rect.left.into(),
            y: rect.top.into(),
            width: (rect.right - rect.left).into(),
            height: (rect.bottom - rect.top).into(),
        }
    }

    /// The pointer in physical screen coordinates.
    pub fn pointer() -> Option<Point> {
        let mut point = POINT { x: 0, y: 0 };
        (unsafe { GetCursorPos(&mut point) } != 0).then(|| Point {
            x: point.x.into(),
            y: point.y.into(),
        })
    }

    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        screens: LPARAM,
    ) -> BOOL {
        // SAFETY: `screens` is the vector `geometry` passes for this one enumeration.
        let screens = unsafe { &mut *(screens as *mut Vec<Screen>) };
        let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        let info_ptr = (&mut info as *mut MONITORINFOEXW).cast::<MONITORINFO>();
        if unsafe { GetMonitorInfoW(monitor, info_ptr) } == 0 {
            return 1;
        }
        let (mut dpi, mut unused) = (96, 96);
        if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused) } < 0 {
            dpi = 96;
        }
        let name = info.szDevice.split(|unit| *unit == 0).next().unwrap_or(&[]);
        screens.push(Screen {
            id: String::from_utf16_lossy(name).into(),
            bounds: rect(info.monitorInfo.rcMonitor),
            work_area: rect(info.monitorInfo.rcWork),
            scale: f64::from(dpi) / 96.0,
        });
        1
    }

    /// The window's frame and every screen, in physical coordinates.
    pub fn geometry(handle: isize) -> Result<(Rect, Vec<Screen>), String> {
        let mut frame: RECT = unsafe { std::mem::zeroed() };
        if unsafe { GetWindowRect(handle as _, &mut frame) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut screens: Vec<Screen> = Vec::new();
        let listed = unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(collect),
                &mut screens as *mut Vec<Screen> as LPARAM,
            )
        };
        if listed == 0 || screens.is_empty() {
            return Err("No screen is available.".to_owned());
        }
        Ok((rect(frame), screens))
    }

    /// Whether a text field of the window is being typed into: the window library
    /// attaches an input method context only while one is.
    pub fn text_input_focused(handle: isize) -> bool {
        unsafe {
            let context = ImmGetContext(handle as _);
            if context.is_null() {
                return false;
            }
            ImmReleaseContext(handle as _, context);
            true
        }
    }

    /// Whether Windows was told not to animate.
    pub fn reduced_motion() -> bool {
        let mut animate: BOOL = 1;
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut animate as *mut BOOL).cast(),
                0,
            )
        };
        read != 0 && animate == 0
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    /// The `NSWindow` an `NSView` is in. Call on the main thread.
    pub fn window_of_view(view: isize) -> Option<isize> {
        let view = view as *const AnyObject;
        if view.is_null() {
            return None;
        }
        // SAFETY: the caller's window library handed out this live view.
        let window: *const AnyObject = unsafe { msg_send![&*view, window] };
        (!window.is_null()).then_some(window as isize)
    }

    /// Whether macOS was told to reduce motion. Call on the main thread.
    pub fn reduced_motion() -> bool {
        // SAFETY: AppKit is loaded in an app with a window, and both messages take
        // no arguments.
        unsafe {
            let workspace: *const AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            if workspace.is_null() {
                return false;
            }
            msg_send![&*workspace, accessibilityDisplayShouldReduceMotion]
        }
    }
}
