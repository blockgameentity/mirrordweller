//! Trying a theme from a folder while writing it (development builds).

use std::path::PathBuf;
use std::time::Duration;

use rune::Tx;
use serde_json::Value;

use super::model::Preview;
use super::{background, derive, load};
use crate::i18n;
use crate::state::State;

const WATCH_EVERY: Duration = Duration::from_millis(1200);

/// React offered this in development and theme kit builds only.
#[must_use]
pub fn available() -> bool {
    cfg!(debug_assertions) || crate::VERSION.contains("devkit")
}

fn read(host: &crate::backend::Host, folder: &str) -> Result<Preview, String> {
    let allow = |path: &std::path::Path| {
        host.ensure_host_read_allowed(path).map_err(|error| error.to_string())
    };
    let dir = PathBuf::from(folder);
    allow(&dir)?;
    if !dir.is_dir() {
        return Err(format!("Theme folder does not exist: {folder}"));
    }
    let css_path = dir.join("theme.css");
    if !css_path.is_file() {
        return Err(format!("Theme folder must contain theme.css: {}", css_path.display()));
    }
    allow(&css_path)?;
    let css = std::fs::read_to_string(&css_path).map_err(|error| error.to_string())?;
    let manifest_path = dir.join("theme.json");
    let manifest = if manifest_path.is_file() {
        allow(&manifest_path)?;
        let json = std::fs::read_to_string(&manifest_path).map_err(|error| error.to_string())?;
        Some(serde_json::from_str::<Value>(&json).map_err(|e| format!("theme.json: {e}"))?)
    } else {
        None
    };
    Ok(from_parts(folder, css, manifest.as_ref()))
}

fn from_parts(folder: &str, css: String, manifest: Option<&Value>) -> Preview {
    let field = |name: &str| manifest.and_then(|m| m.get(name));
    let text = |name: &str| field(name).and_then(Value::as_str).map(str::trim).unwrap_or_default();
    let name = match text("name") {
        "" => super::model::file_name(folder).to_owned(),
        name => name.to_owned(),
    };
    Preview {
        name,
        version: text("version").to_owned(),
        dark_mode: field("darkMode").and_then(Value::as_bool).unwrap_or(true),
        accent_mode: field("accentMode").and_then(Value::as_bool).unwrap_or(false),
        css,
    }
}

/// Reads the folder and applies it. `quiet` for the watcher's rereads.
pub fn read_folder(s: &mut State, quiet: bool) {
    let folder = s.features.themes.folder.trim().to_owned();
    if folder.is_empty() {
        return;
    }
    if !quiet {
        s.features.themes.folder_busy = true;
    }
    let generation = s.features.themes.watch_generation;
    s.backend.blocking(
        "app__community_theme_debug_load_local_theme",
        move |host| read(host, &folder),
        move |s, result, _tx| {
            // A stopped or replaced watch must not bring the preview back.
            if quiet && generation != s.features.themes.watch_generation {
                return;
            }
            s.features.themes.folder_busy = false;
            match result {
                Ok(preview) => {
                    background::stop_for_community(s);
                    s.features.themes.folder_error = None;
                    s.features.themes.preview = Some(preview);
                    derive::rebuild(&mut s.features.themes);
                    load::appearance(s);
                    if !quiet {
                        s.ui.toasts.success(i18n::display("view.community_themes.developer.loaded"));
                    }
                }
                Err(error) => {
                    s.features.themes.folder_error = Some(error.clone());
                    if !quiet {
                        s.ui.toasts.error(error);
                    }
                }
            }
        },
    );
}

pub fn pick(s: &mut State, tx: &mut Tx) {
    let options = crate::features::desktop::dialog_options(&s.features.themes.folder, None, &[]);
    crate::features::desktop::pick_folder(tx, options, |s, picked: Option<PathBuf>, _tx| {
        let Some(folder) = picked else { return };
        if let Some(host) = s.backend.host() {
            host.register_host_file_access(&folder);
        }
        s.features.themes.folder = folder.to_string_lossy().into_owned();
        read_folder(s, false);
        if s.features.themes.watching {
            watch(s);
        }
    });
}

fn watch(s: &mut State) {
    s.features.themes.watch_generation += 1;
    s.features.themes.watching = true;
    tick(s, s.features.themes.watch_generation);
}

/// Waits, rereads and waits again for as long as this watch is wanted.
fn tick(s: &mut State, generation: u64) {
    s.backend.call(
        "themes__watch",
        |_host| async move {
            tokio::time::sleep(WATCH_EVERY).await;
            Ok::<_, String>(())
        },
        move |s, _result, _tx| {
            if generation == s.features.themes.watch_generation && s.features.themes.watching {
                read_folder(s, true);
                tick(s, generation);
            }
        },
    );
}

pub fn toggle_watch(s: &mut State) {
    if s.features.themes.watching {
        stop_watch(s);
    } else if !s.features.themes.folder.trim().is_empty() {
        read_folder(s, false);
        watch(s);
    }
}

fn stop_watch(s: &mut State) {
    s.features.themes.watching = false;
    s.features.themes.watch_generation += 1;
    s.features.themes.folder_error = None;
}

pub fn stop(s: &mut State) {
    stop_watch(s);
    if s.features.themes.preview.take().is_some() {
        derive::rebuild(&mut s.features.themes);
        load::appearance(s);
        s.ui.toasts.success(i18n::display("view.community_themes.developer.stopped"));
    }
}

#[cfg(test)]
mod tests {
    use super::from_parts;
    use serde_json::json;

    #[test]
    fn the_manifest_names_the_preview_and_defaults_to_dark() {
        let plain = from_parts("/x/my-theme", "a".into(), None);
        assert_eq!(plain.name, "my-theme");
        assert!(plain.dark_mode && !plain.accent_mode);
        let manifest = json!({"name": " Fancy ", "version": "2", "darkMode": false, "accentMode": true});
        let named = from_parts("/x/y", "a".into(), Some(&manifest));
        assert_eq!((named.name.as_str(), named.version.as_str()), ("Fancy", "2"));
        assert!(!named.dark_mode && named.accent_mode);
    }
}
