//! The shell's preferences: the same config rows React used, in its formats.

use std::cell::RefCell;
use std::collections::HashMap;

use rune::Tx;
use serde_json::Value;
use vrcx_0_contracts::{ConfigWriteEntry, resolve_config_key};

use super::slice::{self, Shell};
use crate::sidepanel::TabItem;
use crate::state::State;
use crate::statusbar::{Segment, Visibility};

pub const STATUS_PRESETS: &str = "VRCX_statusPresets";
pub const RIGHT_OPEN: &str = "rightSidebarOpen";
pub const NAV_COLLAPSED: &str = "navIsCollapsed";
const ZOOM: &str = "VRCX_ZoomLevel";
pub const TAB_LAYOUT: &str = "sidebarTabLayout";
pub const STATUS_VISIBILITY: &str = "VRCX_statusBarVisibility";
pub const STATUS_CLOCKS: &str = "VRCX_statusBarClocks";
pub const STATUS_CLOCK_COUNT: &str = "VRCX_statusBarClockCount";

thread_local! {
    static TAB_LAYOUT_CACHE: RefCell<Option<(Option<String>, Vec<TabItem>)>> =
        const { RefCell::new(None) };
}

/// The stored row for `key`, if there is one.
#[must_use]
pub fn get<'a>(sh: &'a Shell, key: &str) -> Option<&'a str> {
    let trimmed = key.trim();
    let (prefix, rest): (&[u8], &str) = match trimmed.strip_prefix("config:") {
        Some(rest) => (b"config:", rest),
        None => (b"config:vrcx_", trimmed.strip_prefix("VRCX_").unwrap_or(trimmed)),
    };
    let total = prefix.len() + rest.len();
    if rest.is_ascii() && total <= 128 {
        let mut buf = [0u8; 128];
        buf[..prefix.len()].copy_from_slice(prefix);
        for (dst, &b) in buf[prefix.len()..total].iter_mut().zip(rest.as_bytes()) {
            *dst = b.to_ascii_lowercase();
        }
        if let Ok(resolved) = std::str::from_utf8(&buf[..total]) {
            return sh.config.get(resolved).map(String::as_str);
        }
    }
    sh.config.get(&resolve_config_key(key)).map(String::as_str)
}

#[must_use]
pub fn flag(sh: &Shell, key: &str, default: bool) -> bool {
    get(sh, key).map_or(default, |value| value == "true")
}

/// A string list stored as JSON.
#[must_use]
pub fn list(sh: &Shell, key: &str) -> Vec<String> {
    get(sh, key).and_then(|raw| serde_json::from_str(raw).ok()).unwrap_or_default()
}

/// Writes one row, both into the mirror and to the database.
pub fn set(s: &mut State, key: &str, value: impl Into<String>) {
    let (key, value) = (resolve_config_key(key), value.into());
    let known = slice::edit(s, |sh| {
        let same = sh.config.get(&key) == Some(&value);
        if !same {
            sh.config.insert(key.clone(), value.clone());
            sh.config_writes.0 += 1;
        }
        same
    });
    if known {
        return;
    }
    // Settings keeps its own copy, and puts all of it on the window with every change.
    s.features.settings.prefs.put(&key, value.clone());
    s.backend.call_if(
        "app__config_set_values",
        move |host| async move { host.config_set_values(vec![ConfigWriteEntry { key, value }]) },
        |s, result, _tx| {
            slice::edit(s, |sh| sh.config_writes.1 += 1);
            result.map_err(|error| s.ui.toasts.error(error)).is_err()
        },
    );
}

pub fn set_flag(s: &mut State, key: &str, on: bool) {
    set(s, key, if on { "true" } else { "false" });
}

pub fn set_list(s: &mut State, key: &str, value: &[String]) {
    let json = serde_json::to_string(value).unwrap_or_else(|_| "[]".to_owned());
    set(s, key, json);
}

/// Reads every row once, then applies it to the window.
pub fn load(s: &mut State) {
    let before = slice::read(s, |sh| sh.config_writes);
    s.backend.blocking_if(
        "app__config_list_values",
        |host| host.local_data().config_list_values().map_err(|e| e.to_string()),
        move |s, result, _tx| match result {
            // Something was being written meanwhile, so these rows may be older than it.
            Ok(_) if before.0 != before.1 || slice::read(s, |sh| sh.config_writes) != before => {
                load(s);
                false
            }
            Ok(rows) => {
                let map: HashMap<String, String> =
                    rows.into_iter().map(|row| (row.key, row.value)).collect();
                let changed = slice::edit_ui(s, |sh| {
                    let changed = !sh.config_loaded || sh.config != map;
                    if changed {
                        sh.config = map;
                        sh.config_loaded = true;
                        sh.rev = sh.rev.wrapping_add(1);
                    }
                    changed
                });
                // Read again twice a minute, and mostly nobody wrote there since.
                if changed {
                    let early = s.zoom_early.take();
                    apply(s);
                    // Zoomed before the stored level was read: what was asked for last stays.
                    if let Some(level) = early {
                        s.set_zoom(level);
                    }
                }
                changed
            }
            Err(error) => {
                s.ui.toasts.error(error);
                true
            }
        },
    );
}

/// Puts the loaded rows into the fields of `State` the window draws from.
pub fn apply(s: &mut State) {
    let sh = slice::snapshot(s);
    s.side_panel_open = flag(&sh, RIGHT_OPEN, true);
    s.nav_collapsed = flag(&sh, NAV_COLLAPSED, false);
    if let Some(zoom) = get(&sh, ZOOM).and_then(|raw| raw.parse().ok()) {
        s.set_zoom(crate::themes::clamp_zoom(zoom));
    }
    let layout = get(&sh, TAB_LAYOUT)
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .unwrap_or(Value::Null);
    s.side_panel_layout = crate::sidepanel::normalize_layout(&layout);
    let stored: Value = get(&sh, STATUS_VISIBILITY)
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_default();
    let defaults = Visibility::default();
    s.status_bar = Visibility::from_fn(|segment| {
        stored
            .get(segment.key())
            .and_then(Value::as_bool)
            .unwrap_or_else(|| defaults.is_visible(segment))
    });
    let nav = get(&sh, crate::nav::NAV_CONFIG_KEY)
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok());
    let center = get(&sh, "notificationLayout") != Some("table");
    s.apply_stored_nav(nav.as_ref(), center);
    let prefs = super::dock::prefs::Prefs::read(&sh);
    let sections = super::slice::OpenSections {
        favorites: flag(&sh, "isFriendsGroupFavorites", true),
        online: flag(&sh, "isFriendsGroupOnline", true),
        active: flag(&sh, "isFriendsGroupActive", false),
        offline: flag(&sh, "isFriendsGroupOffline", true),
        same_instance: !flag(&sh, "sidebarGroupByInstanceCollapsed", false),
    };
    slice::edit(s, |sh| {
        sh.prefs = prefs;
        sh.sections = sections;
        sh.collapsed = list(sh, super::dock::prefs::COLLAPSED_GROUPS).into_iter().collect();
    });
}

/// Saves what other code (shortcuts, other features) changed on `State`.
pub fn persist_window(s: &mut State) {
    if !slice::read(s, |sh| sh.config_loaded) {
        return;
    }
    let (open, collapsed) = (s.side_panel_open, s.nav_collapsed);
    let (sh_open, sh_collapsed, layout_changed) = slice::read(s, |sh| {
        let raw = get(sh, TAB_LAYOUT);
        let changed = TAB_LAYOUT_CACHE.with(|cell| {
            let mut slot = cell.borrow_mut();
            let hit = slot
                .as_ref()
                .is_some_and(|(cached_raw, _)| cached_raw.as_deref() == raw);
            if !hit {
                let stored = raw.and_then(|raw| serde_json::from_str::<Value>(raw).ok());
                let normalized = crate::sidepanel::normalize_layout(&stored.unwrap_or(Value::Null));
                *slot = Some((raw.map(str::to_owned), normalized));
            }
            slot.as_ref().is_some_and(|(_, normalized)| *normalized != s.side_panel_layout)
        });
        (flag(sh, RIGHT_OPEN, true), flag(sh, NAV_COLLAPSED, false), changed)
    });
    if layout_changed {
        let serialized = crate::sidepanel::serialize_layout(&s.side_panel_layout);
        set(s, TAB_LAYOUT, serialized);
    }
    if open != sh_open {
        set_flag(s, RIGHT_OPEN, open);
    }
    if collapsed != sh_collapsed {
        set_flag(s, NAV_COLLAPSED, collapsed);
    }
    let zoom = s.zoom_level.to_string();
    if slice::read(s, |sh| get(sh, ZOOM).unwrap_or("100") != zoom) {
        set(s, ZOOM, zoom);
    }
}

pub fn set_segment(s: &mut State, segment: Segment, on: bool) {
    s.status_bar.set(segment, on);
    let map: serde_json::Map<String, Value> = Segment::ALL
        .iter()
        .map(|it| (it.key().to_owned(), Value::Bool(s.status_bar.is_visible(*it))))
        .collect();
    set(s, STATUS_VISIBILITY, Value::Object(map).to_string());
}


/// Reads the status presets again, after the status dialog has stored them.
pub(crate) fn reload_presets(s: &mut State, _tx: &mut Tx) {
    reread(s, STATUS_PRESETS);
}

/// Reads one row again after another part of the window has written it. The
/// short wait lets a write issued just before land first.
pub(super) fn reread(s: &mut State, key: &str) {
    let key = resolve_config_key(key);
    s.backend.call(
        "app__config_list_values",
        |host| async move {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            host.local_data().config_list_values().map_err(|e| e.to_string())
        },
        move |s, result, _tx| match result {
            Ok(rows) => {
                let value = rows.into_iter().find(|row| row.key == key).map(|row| row.value);
                slice::edit(s, |sh| match value {
                    Some(value) => sh.config.insert(key, value),
                    None => sh.config.remove(&key),
                });
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Whether the stored rows have been read yet.
pub fn config_loaded(s: &State) -> bool {
    slice::read(s, |sh| sh.config_loaded)
}
