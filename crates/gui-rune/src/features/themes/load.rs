//! Reading what is stored and what the host holds, and putting it on the window.

use std::collections::HashMap;

use rune::Tx;
use vrcx_0_contracts::{resolve_config_key, ConfigWriteEntry};

use super::wire::{self, Background, Community};
use super::{background, derive, model};
use crate::state::State;
use crate::store::Load;

pub const MODE: &str = "ThemeMode";
pub const COLOR: &str = "VRCX_themeColor";
pub const ACCENT_OVERRIDE: &str = "VRCX_communityThemeAccentOverride";
pub const SCRIM: &str = "backgroundImageScrim";
pub const DECORATION: &str = "backgroundImageDecorationUrl";

/// Reads everything that decides the look; safe to call again.
pub fn start(s: &mut State) {
    s.features.themes.started = true;
    s.backend.blocking(
        "app__config_list_values",
        |host| host.local_data().config_list_values().map_err(|e| e.to_string()),
        |s, result, _tx| match result {
            Ok(rows) => {
                let map: HashMap<String, String> =
                    rows.into_iter().map(|row| (row.key, row.value)).collect();
                stored(s, &map);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
    refresh_community(s);
    s.backend.blocking(
        "app__background_image_state_get",
        |host| wire::read::<Background>(host.background_image_projection()),
        |s, result, tx| match result {
            Ok(projection) => background::apply(s, projection, tx),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn refresh_community(s: &mut State) {
    s.backend.call(
        "app__community_theme_state_get",
        |host| async move {
            let projection =
                host.initialize_community_theme().await.map_err(|e| e.to_string())?;
            wire::read::<Community>(projection)
        },
        |s, result, _tx| match result {
            Ok(projection) => apply_community(s, projection),
            Err(error) => s.features.themes.error = Some(error),
        },
    );
}

fn stored(s: &mut State, config: &HashMap<String, String>) {
    let get = |key: &str| config.get(&resolve_config_key(key)).map(String::as_str);
    let slice = &mut s.features.themes;
    slice.mode = match get(MODE) {
        Some("light") => "light",
        Some("dark") => "dark",
        _ => "system",
    }
    .to_owned();
    slice.accent_override = get(ACCENT_OVERRIDE) == Some("true");
    slice.scrim = model::Scrim::from_stored(get(SCRIM).unwrap_or_default());
    slice.decoration = get(DECORATION).unwrap_or_default().trim().to_owned();
    let color = crate::trust::normalize_theme_color(get(COLOR).unwrap_or_default());
    s.theme_color = color;
    appearance(s);
}

/// Takes a projection unless a newer one is already in.
pub fn apply_community(s: &mut State, projection: Community) {
    let slice = &mut s.features.themes;
    let stale = slice.community.as_ref().is_some_and(|c| c.revision > projection.revision);
    if stale {
        return;
    }
    let css_changed = slice.community.as_ref().map(|c| &c.override_css)
        != Some(&projection.override_css);
    if css_changed && !slice.css_dirty {
        slice.css = rune::TextEdit::new(projection.override_css.clone());
    }
    if projection.override_css_enabled && slice.community.is_none() {
        slice.css_open = true;
    }
    slice.community = Some(projection);
    slice.error = None;
    derive::rebuild(slice);
    appearance(s);
    offer_update(s);
}

/// The scheme follows an active community theme, else the stored mode.
/// "System" is left to the window, which knows what the system says.
pub fn appearance(s: &mut State) {
    if let Some(dark) = derive::forced_dark(&s.features.themes) {
        s.dark = dark;
        return;
    }
    if derive::background_active(&s.features.themes) {
        return;
    }
    match s.features.themes.mode.as_str() {
        "light" => s.dark = false,
        "dark" => s.dark = true,
        _ => {}
    }
}

/// A toast with an Update button, once per new version of the active theme.
fn offer_update(s: &mut State) {
    let Some(community) = &s.features.themes.community else { return };
    let Some(active) = community.installed_theme.as_ref().filter(|_| community.enabled) else {
        return;
    };
    let Some(update) = community.updates.iter().find(|u| u.theme_id == active.theme_id) else {
        return;
    };
    let key = format!("{}@{}", update.theme_id, update.latest_version);
    if s.features.themes.offered.as_deref() == Some(&key) {
        return;
    }
    let title = format!(
        "{} ({} → {})",
        crate::i18n::display_with(
            "view.community_themes.toast.update_available",
            &[("name", &active.theme_name)],
        ),
        update.installed_version,
        update.latest_version
    );
    let id = update.theme_id.clone();
    s.features.themes.offered = Some(key);
    s.ui.toasts.action(
        title,
        crate::i18n::display("view.community_themes.action.update"),
        std::time::Duration::from_secs(60),
        move |s: &mut State, _tx: &mut Tx| super::community::update(s, &id),
    );
}

/// Stores one preference and then lets the settings page reread it.
pub fn save(s: &mut State, key: &str, value: String) {
    let entry = ConfigWriteEntry { key: resolve_config_key(key), value };
    s.backend.blocking(
        "app__config_set_values",
        move |host| host.config_set_values(vec![entry]).map_err(|e| e.to_string()),
        |s, result, _tx| match result {
            // The settings page keeps its own copy of these rows.
            Ok(()) => crate::features::settings::hydrate(s),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Loads the catalog and its download counts.
pub fn catalog(s: &mut State) {
    if s.features.themes.catalog.is_empty() {
        s.features.themes.catalog_load = Load::Loading;
    }
    s.backend.call(
        "app__community_theme_catalog_get",
        |host| async move { host.community_theme_catalog().await },
        |s, result, _tx| {
            let slice = &mut s.features.themes;
            match result {
                Ok(catalog) => {
                    slice.catalog = catalog.themes;
                    slice.catalog_load = Load::Ready;
                }
                // A list already on screen stays.
                Err(error) if slice.catalog.is_empty() => slice.catalog_load = Load::Failed(error),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
    s.backend.call(
        "app__community_theme_stats_get",
        |host| async move { host.community_theme_stats().await },
        |s, result, _tx| {
            // Download counts are decoration: without them the cards show none.
            if let Ok(stats) = result {
                s.features.themes.downloads =
                    stats.into_iter().map(|(id, entry)| (id, entry.downloads)).collect();
            }
        },
    );
}
