//! The background picture: daily, your own, or a VRChat decoration.

use std::path::PathBuf;

use rune::Tx;
use vrcx_0_application::profile::{BackgroundImageConfigureInput as Input, BackgroundImageProviderId};

use super::wire::{self, Background};
use super::{derive, load, model, preview};
use crate::i18n;
use crate::state::State;

pub fn apply(s: &mut State, projection: Background, _tx: &mut Tx) {
    let slice = &mut s.features.themes;
    if slice.background.as_ref().is_some_and(|b| b.revision > projection.revision) {
        return;
    }
    let minutes = projection
        .custom_source
        .as_ref()
        .map_or(60, |source| source.rotation_interval_minutes);
    if slice.background.as_ref().and_then(|b| b.custom_source.as_ref()).map(|c| c.rotation_interval_minutes)
        != Some(minutes)
    {
        slice.minutes = rune::TextEdit::new(minutes.to_string());
    }
    slice.background = Some(projection);
    derive::rebuild(slice);
    load::appearance(s);
    preview::load(s);
}

/// One change to the background; `done` is the toast when it took effect.
fn configure(s: &mut State, input: Option<Input>, done: Option<&'static str>) {
    s.features.themes.background_busy = true;
    let call = match input {
        Some(_) => "app__background_image_configure",
        None => "app__background_image_refresh",
    };
    s.backend.call(
        call,
        move |host| async move {
            let projection = match input {
                Some(input) => host.configure_background_image(input).await,
                None => host.refresh_background_image(true).await,
            }
            .map_err(|error| error.to_string())?;
            wire::read::<Background>(projection)
        },
        move |s, result, tx| {
            s.features.themes.background_busy = false;
            match result {
                Ok(projection) => {
                    let enabled = projection.enabled;
                    apply(s, projection, tx);
                    if enabled {
                        // The host turns community themes off for a picture.
                        s.features.themes.preview = None;
                        load::refresh_community(s);
                        if let Some(key) = done {
                            s.ui.toasts.success(i18n::display(key));
                        }
                    }
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

const ENABLED: &str = "view.background_image.toast.enabled";

fn set_decoration_url(s: &mut State, url: String) {
    s.features.themes.decoration = url.clone();
    load::save(s, load::DECORATION, url);
    derive::rebuild(&mut s.features.themes);
    load::appearance(s);
    preview::load(s);
}

pub fn decorate(s: &mut State, url: String) {
    if url.is_empty() {
        return;
    }
    if s.features.themes.decoration.is_empty() {
        configure(s, Some(Input::Disable), None);
    }
    s.features.themes.preview = None;
    set_decoration_url(s, url);
    super::community::disable_quietly(s);
    s.ui.toasts.success(i18n::display(ENABLED));
}

fn clear_decoration(s: &mut State) {
    if !s.features.themes.decoration.is_empty() {
        set_decoration_url(s, String::new());
    }
}

pub fn disable(s: &mut State) {
    if s.features.themes.decoration.is_empty() {
        configure(s, Some(Input::Disable), None);
    } else {
        clear_decoration(s);
    }
}

/// A community theme and a picture do not go together.
pub fn stop_for_community(s: &mut State) {
    if derive::background_active(&s.features.themes) {
        disable(s);
    }
}

/// `daily`, `custom` or `decoration`.
pub fn set_mode(s: &mut State, mode: &str) {
    match mode {
        "daily" => {
            clear_decoration(s);
            configure(s, Some(Input::EnableDaily { provider_id: None }), Some(ENABLED));
        }
        "custom" => {
            clear_decoration(s);
            configure(s, Some(Input::EnableCustom), Some(ENABLED));
        }
        "decoration" => {
            let current = s.features.themes.decoration.clone();
            let url = crate::profilebackgrounds::background_keys()
                .iter()
                .filter_map(|key| crate::profilebackgrounds::background_url(key))
                .find(|url| *url == current)
                .or_else(|| {
                    crate::profilebackgrounds::background_keys()
                        .first()
                        .and_then(|key| crate::profilebackgrounds::background_url(key))
                });
            decorate(s, url.unwrap_or_default());
        }
        _ => disable(s),
    }
}

/// The mode to switch to when the picture source is picked.
pub fn resume(s: &mut State) {
    let slice = &s.features.themes;
    let bg = slice.background.as_ref();
    let mode = if !slice.decoration.is_empty() {
        "decoration"
    } else if bg.is_some_and(|b| b.mode == "custom" && b.custom_source.is_some()) {
        "custom"
    } else {
        "daily"
    };
    if mode == "decoration" {
        super::community::disable_quietly(s);
    }
    set_mode(s, mode);
}

pub fn set_provider(s: &mut State, key: &str) {
    let provider_id = match key {
        "aic-public-domain" => BackgroundImageProviderId::AicPublicDomain,
        "nasa-apod-safe" => BackgroundImageProviderId::NasaApodSafe,
        _ => BackgroundImageProviderId::NasaEpic,
    };
    let daily = s
        .features
        .themes
        .background
        .as_ref()
        .is_some_and(|b| b.enabled && b.mode == "daily");
    let done = if daily { ENABLED } else { "common.settings_saved" };
    configure(s, Some(Input::SetProvider { provider_id }), Some(done));
}

pub fn set_scrim(s: &mut State, scrim: model::Scrim) {
    s.features.themes.scrim = scrim;
    load::save(s, load::SCRIM, scrim.key().to_owned());
}

pub fn set_rotation(s: &mut State, minutes: u16) {
    let minutes = minutes.clamp(1, model::MAX_ROTATION);
    s.features.themes.minutes = rune::TextEdit::new(minutes.to_string());
    configure(
        s,
        Some(Input::SetRotationIntervalMinutes { rotation_interval_minutes: minutes }),
        Some("common.settings_saved"),
    );
}

/// The typed interval, or the stored one back when it is no interval.
pub fn commit_rotation(s: &mut State) {
    let typed = s.features.themes.minutes.text.trim().parse::<u16>().ok();
    match typed.filter(|m| (1..=model::MAX_ROTATION).contains(m)) {
        Some(minutes) => set_rotation(s, minutes),
        None => {
            let stored = s
                .features
                .themes
                .background
                .as_ref()
                .and_then(|b| b.custom_source.as_ref())
                .map_or(60, |c| c.rotation_interval_minutes);
            s.features.themes.minutes = rune::TextEdit::new(stored.to_string());
        }
    }
}

pub fn refresh(s: &mut State) {
    let folder = s
        .features
        .themes
        .background
        .as_ref()
        .is_some_and(|b| b.mode == "custom" && b.custom_source.as_ref().is_some_and(|c| c.kind == "folder"));
    configure(s, None, (!folder).then_some("view.background_image.toast.refreshed"));
}

/// Where the next file or folder dialog starts.
fn start_path(s: &State) -> String {
    let Some(source) = s.features.themes.background.as_ref().and_then(|b| b.custom_source.as_ref())
    else {
        return String::new();
    };
    if source.kind == "folder" && !source.folder_path.is_empty() {
        source.folder_path.clone()
    } else {
        source.paths.first().cloned().unwrap_or_default()
    }
}

pub fn choose_files(s: &mut State, tx: &mut Tx) {
    let options = crate::features::desktop::dialog_options(
        &start_path(s),
        None,
        &[(&crate::i18n::t("ui.shell.filter_images", "Images"), &vrcx_0_runtime_host_desktop::BACKGROUND_IMAGE_EXTENSIONS)],
    );
    crate::features::desktop::pick_files(tx, options, |s, picked, _tx| {
        if picked.is_empty() {
            return;
        }
        let paths = picked.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        s.backend.blocking(
            "app__open_background_image_files_selector_dialog",
            |host| {
                let files = vrcx_0_runtime_host_desktop::background_image_files_from_paths(paths);
                for file in &files {
                    host.register_host_file_access(file);
                }
                Ok::<_, String>(files)
            },
            |s, result, _tx| match result {
                Ok(paths) if paths.is_empty() => {
                    s.ui.toasts.error(i18n::display("view.background_image.toast.no_images"));
                }
                Ok(paths) => {
                    clear_decoration(s);
                    configure(s, Some(Input::SetCustomFiles { paths }), Some(ENABLED));
                }
                Err(error) => s.ui.toasts.error(error),
            },
        );
    });
}

pub fn choose_folder(s: &mut State, tx: &mut Tx) {
    let options = crate::features::desktop::dialog_options(&start_path(s), None, &[]);
    crate::features::desktop::pick_folder(tx, options, |s, picked: Option<PathBuf>, _tx| {
        let Some(folder) = picked else { return };
        if let Some(host) = s.backend.host() {
            host.register_host_file_access(&folder);
        }
        clear_decoration(s);
        let folder_path = folder.to_string_lossy().into_owned();
        configure(s, Some(Input::SetCustomFolder { folder_path }), Some(ENABLED));
    });
}

pub fn show_in_folder(s: &mut State) {
    let path = s
        .features
        .themes
        .background
        .as_ref()
        .and_then(|b| b.snapshot.as_ref())
        .and_then(|snapshot| snapshot.image_path.clone());
    let Some(path) = path else { return };
    s.backend.blocking(
        "app__open_folder_and_select_item",
        move |_| {
            vrcx_0_host_desktop::shell_actions::open_folder_and_select_item(&path, false)
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            if result.is_err() {
                s.ui.toasts.error(i18n::display("view.background_image.toast.failed_to_open_folder"));
            }
        },
    );
}
