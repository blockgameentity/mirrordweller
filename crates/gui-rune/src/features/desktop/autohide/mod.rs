//! Sidebar auto-hide: a sidebar window left at a screen edge slides out of sight and
//! comes back when the pointer touches that edge. Windows and macOS only, as before.
//!
//! The decisions are the runtime host's [`SidebarAutoHide`]; this feeds it samples and
//! carries out what it asks, through [`Desk`].

mod native;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use rune::Tx;
use tokio::sync::watch;
use vrcx_0_runtime_host_desktop::sidebar_auto_hide::{
    Action, Point, Rect, Sample, Screen, SidebarAutoHide, visible_position,
};

use crate::i18n;
use crate::state::State;

const KEY: &str = "VRCX_SidebarAutoHide";

/// Whether this system can tuck the window away.
pub const SUPPORTED: bool = cfg!(any(windows, target_os = "macos"));

/// What the system says at one moment.
struct Conditions {
    pointer_down: bool,
    blocked: bool,
    reveal_allowed: bool,
    visible: bool,
    minimized: bool,
    maximized: bool,
}

/// The window and the desktop around it.
trait Desk {
    fn geometry(&mut self) -> Result<(Rect, Vec<Screen>), String>;
    fn pointer(&mut self) -> Option<Point>;
    fn conditions(&mut self, verify_reveal: bool, now: Instant) -> Result<Conditions, String>;
    fn place(&mut self, point: Point, raise: bool) -> Result<(), String>;
    fn taskbar_button(&mut self, shown: bool) -> Result<(), String>;
}

#[derive(Default)]
struct Control {
    /// Tucked away with the window hidden to the tray.
    parked: bool,
    failed: bool,
    machine: SidebarAutoHide,
    geometry: Option<(Rect, Vec<Screen>)>,
    sampled_at: Option<Instant>,
}

impl Control {
    fn interval(&self, wanted: bool) -> Option<Duration> {
        (wanted && !self.parked && !self.failed).then(|| self.machine.interval())
    }

    /// Screens are listed at most once a second, unless something moved.
    fn geometry(
        &mut self,
        desk: &mut impl Desk,
        now: Instant,
    ) -> Result<(Rect, Vec<Screen>), String> {
        let fresh = self
            .sampled_at
            .is_some_and(|last| now.duration_since(last) < Duration::from_secs(1));
        if let (true, Some(geometry)) = (fresh, &self.geometry) {
            return Ok(geometry.clone());
        }
        let geometry = desk.geometry()?;
        self.geometry = Some(geometry.clone());
        self.sampled_at = Some(now);
        Ok(geometry)
    }

    /// Brings a tucked window back and forgets where it was docked.
    fn recover(&mut self, desk: &mut impl Desk) -> Result<(), String> {
        self.sampled_at = None;
        desk.taskbar_button(true)?;
        let pending = self.machine.recovery_bounds();
        if pending.is_some() || self.failed {
            let (current, screens) = desk.geometry()?;
            let bounds = pending.unwrap_or(current);
            let frame = Rect {
                width: current.width,
                height: current.height,
                ..bounds
            };
            let point = visible_position(frame, &screens)
                .ok_or("No screen is available for window recovery.")?;
            desk.place(point, true)?;
        }
        self.machine.reset();
        Ok(())
    }

    fn step(
        &mut self,
        desk: &mut impl Desk,
        now: Instant,
        app_blocked: bool,
        reduced_motion: bool,
    ) -> Result<(), String> {
        let (rect, screens) = self.geometry(desk, now)?;
        let pointer = desk.pointer();
        let verify = self.machine.is_hidden_edge_hovered(pointer);
        let conditions = desk.conditions(verify, now)?;
        let sample = Sample {
            rect,
            screens,
            pointer,
            pointer_down: conditions.pointer_down,
            visible: conditions.visible,
            minimized: conditions.minimized,
            maximized: conditions.maximized,
            blocked: app_blocked || conditions.blocked,
            reveal_allowed: conditions.reveal_allowed,
            reduced_motion,
            frame_inset: 0.0,
        };
        let geometry = &mut self.geometry;
        self.machine.tick(now, &sample, |action, _| {
            let point = match action {
                Action::Move(point) => {
                    desk.place(point, false)?;
                    point
                }
                Action::Hide(point) => {
                    desk.place(point, false)?;
                    desk.taskbar_button(false)?;
                    point
                }
                Action::Reveal(point) => {
                    desk.taskbar_button(true)?;
                    desk.place(point, true)?;
                    point
                }
            };
            if let Some((rect, _)) = geometry {
                rect.x = point.x;
                rect.y = point.y;
            }
            Ok::<(), String>(())
        })
    }
}

thread_local! {
    static CONTROL: RefCell<Control> = RefCell::default();
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    /// How often the timer should look, or not at all.
    static TIMER: RefCell<Option<watch::Sender<Option<Duration>>>> = const { RefCell::new(None) };
}

/// Reads the setting and starts the timer, which sleeps until there is a sidebar.
pub fn start(s: &mut State) {
    let Some(host) = s.backend.host() else {
        return;
    };
    ENABLED.set(SUPPORTED && host.storage_get(KEY).as_deref() != Some("false"));
    let (Some(tasks), true) = (s.backend.runtime_handle(), SUPPORTED) else {
        return;
    };
    let app = host.app().clone();
    let (timer, mut wait) = watch::channel(None::<Duration>);
    TIMER.set(Some(timer));
    tasks.spawn(async move {
        loop {
            let interval = *wait.borrow_and_update();
            match interval {
                Some(interval) => {
                    tokio::time::sleep(interval).await;
                    app.update_if(tick);
                }
                None => {
                    if wait.changed().await.is_err() {
                        break;
                    }
                }
            }
        }
    });
}

fn wanted(s: &State) -> bool {
    ENABLED.get() && s.window_sidebar_mode && s.signed_in
}

fn publish(interval: Option<Duration>) {
    TIMER.with_borrow(|timer| {
        if let Some(timer) = timer {
            timer.send_if_modified(|current| std::mem::replace(current, interval) != interval);
        }
    });
}

/// Wakes or stops the timer. Call after the window mode may have changed.
pub fn sync(s: &State) {
    publish(CONTROL.with_borrow(|control| control.interval(wanted(s))));
}

/// One look. True if the state changed.
fn tick(s: &mut State, _tx: &mut Tx) -> bool {
    if CONTROL.with_borrow(|control| control.interval(wanted(s))).is_none() {
        publish(None);
        return false;
    }
    let Some(mut desk) = native::desk(s) else {
        return false;
    };
    let dialog = s.ui.open.is_some()
        || s.ui.confirm.is_some()
        || s.privacy_lock.open
        || s.shortcuts_open
        || s.quick_search_open
        || s.assistant.open
        || s.features.desktop.recording.is_some()
        || crate::ui::open::layer_open();
    let reduced = native::reduced_motion()
        || s.backend
            .host()
            .is_some_and(|host| host.config_bool("reducedMotionAndBlur", false));
    let result = CONTROL.with_borrow_mut(|control| {
        control
            .step(&mut desk, Instant::now(), dialog, reduced)
            .inspect_err(|error| {
                control.failed = true;
                let recovery = control.recover(&mut desk);
                tracing::warn!(%error, ?recovery, "sidebar auto-hide stopped after a window error");
            })
    });
    sync(s);
    if result.is_err() {
        s.ui
            .toasts
            .error(i18n::display("side_panel.settings.auto_hide.paused"));
    }
    result.is_err()
}

fn recover_now(s: &State) {
    let Some(mut desk) = native::desk(s) else {
        return;
    };
    CONTROL.with_borrow_mut(|control| {
        if let Err(error) = control.recover(&mut desk) {
            control.failed = true;
            tracing::warn!(%error, "failed to restore the edge-hidden window");
        }
    });
}

/// Brings the window back before its size or mode changes, and clears an earlier
/// failure, as changing the mode did in React.
pub fn recover(s: &State) {
    recover_now(s);
    CONTROL.with_borrow_mut(|control| control.failed = false);
    sync(s);
}

/// Before hiding to the tray (`true`) and after showing again (`false`).
pub fn park(s: &State, parked: bool) {
    CONTROL.with_borrow_mut(|control| control.parked = parked);
    recover_now(s);
    if !parked {
        CONTROL.with_borrow_mut(|control| control.failed = false);
    }
    sync(s);
}

/// Whether the window is off at its edge.
pub fn is_hidden() -> bool {
    CONTROL.with_borrow(|control| control.machine.is_hidden() || control.machine.is_animating())
}

/// Whether the sidebar's settings should offer the switch.
pub fn offered(s: &State) -> bool {
    SUPPORTED && s.window_sidebar_mode
}

/// Whether a window error stopped hiding until the mode changes.
pub fn paused() -> bool {
    CONTROL.with_borrow(|control| control.failed)
}

pub fn enabled() -> bool {
    ENABLED.get()
}

pub fn set_enabled(s: &mut State, enabled: bool) {
    recover(s);
    ENABLED.set(SUPPORTED && enabled);
    if let Some(host) = s.backend.host() {
        host.storage_set(KEY.into(), enabled.to_string());
    }
    sync(s);
}
