//! Loading every stored preference, and putting the ones other parts of the
//! window read into [`State`].

use std::collections::HashMap;

use serde_json::Value;

use super::custom;
use super::prefs::Prefs;
use crate::state::{Renderer, Route, State};
use crate::statusbar::{Segment, Visibility};
use crate::store::Load;

struct Loaded {
    config: HashMap<String, String>,
    storage: HashMap<String, String>,
    facts: Facts,
    fonts: Option<Vec<String>>,
}

/// What this machine can do, asked once with the preferences.
#[derive(Debug, Clone, Copy)]
pub struct Facts {
    pub game_log: bool,
    pub desktop_widget: bool,
}

impl Default for Facts {
    fn default() -> Self {
        Self { game_log: true, desktop_widget: false }
    }
}

/// Loads the preferences; the app calls it at start and after sign-in.
pub fn hydrate(s: &mut State) {
    if !matches!(s.features.settings.load, Load::Ready) {
        s.features.settings.load = Load::Loading;
    }
    s.backend.blocking(
        "appConfigListValues",
        |host| {
            let config: HashMap<String, String> = host
                .local_data()
                .config_list_values()
                .map_err(|error| error.to_string())?
                .into_iter()
                .map(|entry| (entry.key, entry.value))
                .collect();
            let storage = host.storage_snapshot();
            let stored_font = config
                .get(&super::prefs::config_key("VRCX_fontFamily"))
                .or_else(|| storage.get("VRCX_fontFamily"))
                .map(String::as_str)
                .unwrap_or_default();
            let needs_installed_fonts = !matches!(
                stored_font,
                "" | "geist" | "inter" | "system_ui" | "custom"
            );
            let fonts = needs_installed_fonts
                .then(vrcx_0_host_desktop::system_fonts::list_installed_font_families);
            let capabilities = vrcx_0_host_desktop::host_capabilities::current_host_capabilities();
            Ok::<_, String>(Loaded {
                config,
                storage,
                fonts,
                facts: Facts {
                    game_log: capabilities.runtime_game_log_ingest.supported,
                    desktop_widget: host.desktop_widget().snapshot().supported,
                },
            })
        },
        |s, result, tx| match result {
            Ok(loaded) => {
                let slice = &mut s.features.settings;
                slice.prefs = Prefs { config: loaded.config, storage: loaded.storage };
                slice.facts = loaded.facts;
                if let Some(fonts) = loaded.fonts {
                    slice.custom.font.installed = fonts;
                    slice.custom.font.load = Load::Ready;
                }
                slice.load = Load::Ready;
                // A zoom set since the rows were read is newer than them.
                if s.zoom_early.is_some() || crate::shell::config_loaded(s) {
                    s.features.settings.prefs.put("VRCX_ZoomLevel", s.zoom_level.to_string());
                }
                apply(s);
                super::text::sync(s);
                settle_table_density(s);
                custom::api::check_startup(s);
                custom::fonts::apply(s, tx);
                if s.route == Route::Settings {
                    let tab = s.features.settings.tab();
                    custom::load_tab(s, tab, tx);
                }
            }
            Err(error) => s.features.settings.load = Load::Failed(error),
        },
    );
}

/// Older profiles only had `compactTableMode`; write the density it meant.
fn settle_table_density(s: &mut State) {
    let prefs = &s.features.settings.prefs;
    let stored = prefs.raw("tableDensity");
    let wanted = normalize_density(stored, prefs.bool("compactTableMode"));
    if stored != Some(wanted) {
        super::save::save(s, "tableDensity", wanted);
    }
}

#[must_use]
pub fn normalize_density(stored: Option<&str>, compact: bool) -> &'static str {
    match stored {
        Some("standard") => "standard",
        Some("compact") => "compact",
        Some("comfortable") => "comfortable",
        _ if compact => "compact",
        _ => "standard",
    }
}

/// Copies what the window itself draws from the stored strings.
pub fn apply(s: &mut State) {
    let prefs = &s.features.settings.prefs;
    // "system" keeps what the window already shows: Rune follows the OS there.
    match prefs.str("ThemeMode").as_str() {
        "light" => s.dark = false,
        "system" => {}
        _ => s.dark = true,
    }
    let color = prefs.str("VRCX_themeColor");
    let zoom = crate::themes::clamp_zoom(prefs.int("VRCX_ZoomLevel"));
    let language = prefs.str("appLanguage");
    crate::i18n::moment::set_style(prefs.bool("dtHour12"), prefs.bool("dtIsoFormat"));
    let collapsed = prefs.bool("navIsCollapsed");
    let side_panel = prefs.bool("rightSidebarOpen");
    let group_instances = prefs.bool("sidebarShowGroupInstances");
    let proxy = prefs.bool("VRCX_ProxyEnabled");
    let hints = prefs.raw("VRCX_shortcutHintsVisible").map(|value| value == "true");
    let nav = prefs
        .raw("VRCX_customNavMenuLayoutList")
        .and_then(|value| serde_json::from_str::<Value>(value).ok());
    let notification_center = prefs.str("notificationLayout") == "notification-center";
    let status = status_visibility(prefs.raw("VRCX_statusBarVisibility"));
    let clocks = clock_offsets(prefs.raw("VRCX_statusBarClocks"), prefs.raw("VRCX_statusBarClockCount"));

    // A preset key or the user's own `#rrggbb`; nothing stored keeps what shows.
    if !color.is_empty() {
        s.theme_color = crate::trust::normalize_theme_color(&color);
    }
    // A theme made for one scheme wins over the stored mode.
    if let Some(theme) = crate::features::themes::palette(s) {
        s.dark = theme.dark;
    }
    s.set_zoom(zoom);
    crate::i18n::set_language(&language);
    s.login_language = language;
    s.nav_collapsed = collapsed;
    s.side_panel_open = side_panel;
    s.show_group_instances = group_instances;
    s.proxy_enabled = proxy;
    if let Some(hints) = hints {
        s.shortcut_hints_visible = hints;
    }
    s.apply_stored_nav(nav.as_ref(), notification_center);
    s.status_bar = status;
    if let Some(clocks) = clocks {
        s.clock_offsets = clocks;
    }
    let software = s.features.settings.prefs.raw(super::RENDERER_KEY) == Some("software");
    s.renderer = if software || !s.gpu_available { Renderer::Cpu } else { Renderer::Gpu };
}

fn status_visibility(stored: Option<&str>) -> Visibility {
    let parsed: Option<Value> = stored.and_then(|value| serde_json::from_str(value).ok());
    let default = Visibility::default();
    Visibility::from_fn(|segment: Segment| {
        parsed
            .as_ref()
            .and_then(|value| value.get(segment.key()))
            .and_then(Value::as_bool)
            .unwrap_or_else(|| default.is_visible(segment))
    })
}

/// The shown clocks as UTC offsets in minutes, or `None` when none are stored.
fn clock_offsets(clocks: Option<&str>, count: Option<&str>) -> Option<Vec<i32>> {
    let parsed: Vec<Value> = serde_json::from_str(clocks?).ok()?;
    let count = count.and_then(|value| value.parse::<usize>().ok()).unwrap_or(1).min(3);
    Some(
        parsed
            .iter()
            .take(count)
            .map(|entry| {
                let value = entry.get("offset").or_else(|| entry.get("timezone")).unwrap_or(entry);
                let hours = value
                    .as_f64()
                    .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
                    .unwrap_or(0.0);
                (hours.clamp(-12.0, 14.0) * 60.0) as i32
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_falls_back_to_the_old_compact_switch() {
        assert_eq!(normalize_density(None, true), "compact");
        assert_eq!(normalize_density(Some("odd"), false), "standard");
        assert_eq!(normalize_density(Some("comfortable"), true), "comfortable");
    }

    #[test]
    fn clocks_are_hours_in_storage_and_minutes_on_screen() {
        let stored = r#"[{"offset":9},{"offset":"-5"},{"offset":0}]"#;
        assert_eq!(clock_offsets(Some(stored), Some("2")), Some(vec![540, -300]));
        assert_eq!(clock_offsets(None, Some("2")), None);
    }

    #[test]
    fn applying_reads_the_stored_keys() {
        let mut s = State::default();
        for (name, value) in [("ThemeMode", "light"), ("navIsCollapsed", "true"), ("VRCX_ZoomLevel", "125")] {
            s.features.settings.prefs.put(name, value.to_owned());
        }
        apply(&mut s);
        assert!(!s.dark && s.nav_collapsed);
        assert_eq!(s.zoom_level, 125);
        assert_eq!(crate::features::settings::prefs::config_key("VRCX_themeColor"), "config:vrcx_themecolor");
    }

    #[test]
    fn a_custom_accent_and_a_themes_own_scheme_survive_applying() {
        let mut s = State::default();
        crate::features::themes::demo_enabled(&mut s);
        for (name, value) in [("ThemeMode", "light"), ("VRCX_themeColor", "#A1B2C3")] {
            s.features.settings.prefs.put(name, value.to_owned());
        }
        apply(&mut s);
        assert_eq!(s.theme_color, "#a1b2c3");
        assert!(s.dark, "the theme is a dark one");
    }
}
