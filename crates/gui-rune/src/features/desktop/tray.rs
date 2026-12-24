//! The notification-area icon: its picture, tooltip and menu, refreshed as state changes.

use std::cell::RefCell;

use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, Tx};

use super::menu::{self, Entry};
use super::mode;
use crate::state::State;

#[cfg(windows)]
const ICON: &[u8] = include_bytes!("../../../assets/icons/tray-28.png");
#[cfg(windows)]
const NOTIFY_ICON: &[u8] = include_bytes!("../../../assets/icons/tray-notify-28.png");
#[cfg(not(windows))]
const ICON: &[u8] = include_bytes!("../../../assets/icons/icon.png");
#[cfg(not(windows))]
const NOTIFY_ICON: &[u8] = include_bytes!("../../../assets/icons/icon_notify.png");

#[derive(Clone, Copy, PartialEq, Eq)]
struct TrayKey {
    config_gen: u64,
    unseen: bool,
    reconnecting: bool,
    sidebar: bool,
    background: bool,
    locked: bool,
    has_lock_user: bool,
    quiet: vrcx_0_runtime_host_desktop::notification::NotificationDoNotDisturbMode,
    isolation: bool,
    widget_supported: bool,
    widget_enabled: bool,
    widget_pinned: bool,
    widget_through: bool,
}

fn tray_key(s: &State) -> Option<TrayKey> {
    let host = s.backend.host()?;
    let lock = host.privacy_lock().snapshot();
    let widget = host.desktop_widget().snapshot();
    Some(TrayKey {
        config_gen: host.local_data().database().config_generation(),
        unseen: s.ui.tray.unseen,
        reconnecting: menu::RECONNECTING.load(std::sync::atomic::Ordering::Relaxed),
        sidebar: s.window_sidebar_mode,
        background: mode::is_background(host),
        locked: lock.locked,
        has_lock_user: !lock.user_id.is_empty(),
        quiet: host.notification_do_not_disturb_snapshot().mode,
        isolation: host.game_isolation_snapshot().enabled,
        widget_supported: widget.supported,
        widget_enabled: widget.enabled,
        widget_pinned: widget.pinned,
        widget_through: widget.click_through,
    })
}

thread_local! {
    /// The live icon and what it last showed. Trays belong to the UI thread.
    static TRAY: RefCell<Option<(Tray, Model, Option<TrayKey>)>> = const { RefCell::new(None) };
}

#[derive(Clone, PartialEq, Eq)]
struct Model {
    entries: Vec<Entry>,
    tooltip: String,
    unseen: bool,
}

fn model(s: &State) -> Option<Model> {
    let host = s.backend.host()?;
    let unseen = s.ui.tray.unseen;
    Some(Model {
        entries: menu::entries(s, host),
        tooltip: menu::tooltip(host, unseen),
        unseen,
    })
}

fn icon(unseen: bool) -> Option<TrayIcon> {
    let bytes = if unseen { NOTIFY_ICON } else { ICON };
    let image = rune::image::png_rgba8(bytes).ok()?;
    let (width, height) = (image.width(), image.height());
    Some(TrayIcon::rgba(width, height, image.into_raw()))
}

fn items(entries: &[Entry]) -> Vec<TrayItem> {
    entries
        .iter()
        .map(|entry| match entry {
            Entry::Separator => TrayItem::Separator,
            Entry::Item {
                id,
                label,
                checked,
                enabled,
            } => match checked {
                Some(on) => TrayItem::check(*id, label.clone(), *on),
                None => TrayItem::action(*id, label.clone()),
            }
            .enabled(*enabled),
        })
        .collect()
}

pub fn create(s: &State, app: AppHandle<State>) {
    let (Some(model), false) = (model(s), exists()) else {
        return;
    };
    let Some(icon) = icon(model.unseen) else {
        return;
    };
    let key = tray_key(s);
    let spec = TraySpec::new("vrcx-0", crate::TITLE, icon)
        .tooltip(model.tooltip.clone())
        .menu(items(&model.entries));
    let tray = Tray::new(spec, move |event| {
        app.update(move |s, tx| on_event(s, event, tx));
    });
    match tray {
        Ok(tray) => TRAY.set(Some((tray, model, key))),
        Err(error) => tracing::warn!(%error, "no tray icon"),
    }
}

pub fn exists() -> bool {
    TRAY.with_borrow(Option::is_some)
}

pub fn remove() {
    TRAY.set(None);
}

/// Pushes what changed since the last look; cheap enough to call on a timer.
pub fn refresh(s: &State) {
    if !exists() {
        return;
    }
    let Some(key) = tray_key(s) else {
        return;
    };
    let unchanged = TRAY.with_borrow(|slot| {
        slot.as_ref().is_some_and(|(_, _, last)| *last == Some(key))
    });
    if unchanged {
        return;
    }
    let Some(next) = model(s) else {
        return;
    };
    TRAY.with_borrow_mut(|slot| {
        let Some((tray, shown, last)) = slot else {
            return;
        };
        *last = Some(key);
        if *shown == next {
            return;
        }
        if shown.entries != next.entries {
            tray.set_menu(items(&next.entries));
        }
        if shown.tooltip != next.tooltip {
            tray.set_tooltip(next.tooltip.clone());
        }
        if shown.unseen != next.unseen {
            let changed = icon(next.unseen).map(|icon| tray.set_icon(icon));
            if let Some(Err(error)) = changed {
                tracing::warn!(%error, "failed to change the tray icon");
            }
        }
        *shown = next;
    });
}

fn on_event(s: &mut State, event: TrayEvent, tx: &mut Tx) {
    match event {
        TrayEvent::Activate { token } => {
            mode::show(s, tx);
            // Wayland only lets the window come forward with the click's token.
            if let (Some(token), Some(host)) = (token, s.backend.host()) {
                host.app().activate(token);
            }
        }
        TrayEvent::Menu(id) => menu::pick(s, &id, tx),
        _ => {}
    }
    refresh(s);
}
