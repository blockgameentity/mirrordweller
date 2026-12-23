//! Loading and saving VRChat's configuration and tending its asset cache.

use rune::{TextEdit, Tx};
use vrcx_0_host_desktop::host_capabilities::HostCapability;
use vrcx_0_host_desktop::{asset_bundle_cache, shell_actions};

use super::common::{words, with};
use super::config_model::{self, Config};
use super::pick;
use crate::state::State;
use crate::ui::Confirm;

/// The keys typed into, in the order of [`ConfigForm::edits`].
pub(super) const FIELDS: [&str; 5] = [
    "cache_size",
    "cache_expiry_delay",
    "cache_directory",
    "picture_output_folder",
    "fpv_steadycam_fov",
];
const GIB: f64 = 1_073_741_824.0;

#[derive(Debug, Clone, Default)]
pub(super) struct ConfigForm {
    pub config: Config,
    pub edits: [TextEdit; 5],
    pub loading: bool,
    pub saving: bool,
    pub loaded: bool,
    pub cache_bytes: Option<i64>,
    pub cache_busy: bool,
    /// The text to write once the old cache's fate is chosen.
    pub moving: Option<String>,
}

fn data(s: &mut State) -> &mut ConfigForm {
    &mut s.features.maintenance.config
}

fn failed(s: &mut State, key: &str, error: &str) {
    let what = words(&format!("host.system_dialogs.toast.{key}"));
    s.ui.toasts.error(format!("{what} {error}"));
}

pub(super) fn load(s: &mut State) {
    if s.backend.is_online() && !super::registry::gate(s, HostCapability::VrchatPathDiscovery) {
        return;
    }
    *data(s) = ConfigForm {
        loading: true,
        ..ConfigForm::default()
    };
    s.backend.blocking(
        "app__read_config_file_safe",
        |_host| shell_actions::read_config_file_safe().map_err(|error| error.to_string()),
        |s, result, _tx| {
            data(s).loading = false;
            match result.and_then(|json| config_model::parse(&json)) {
                Ok(config) => fill(data(s), config),
                Err(error) => failed(s, "failed_to_load_vrchat_configuration", &error),
            }
        },
    );
    refresh_size(s);
}

pub(super) fn fill(form: &mut ConfigForm, config: Config) {
    form.edits = FIELDS.map(|key| TextEdit::new(config_model::text_of(&config, key)));
    form.config = config;
    form.loaded = true;
}

/// The form with what was typed put back into it.
pub(super) fn edited(form: &ConfigForm) -> Config {
    let mut config = form.config.clone();
    for (key, edit) in FIELDS.iter().zip(&form.edits) {
        let typed = edit.text.trim();
        if typed != config_model::text_of(&config, key) {
            config.insert((*key).to_owned(), typed.into());
        }
    }
    config
}

pub(super) fn refresh_size(s: &mut State) {
    data(s).cache_bytes = None;
    s.backend.blocking(
        "app__get_cache_size",
        |_host| Ok::<_, String>(asset_bundle_cache::cache_size()),
        |s, result, _tx| data(s).cache_bytes = result.ok(),
    );
}

pub(super) fn size_words(bytes: Option<i64>) -> String {
    bytes.map_or_else(
        || words("common.loading"),
        |bytes| format!("{:.2} GB", bytes as f64 / GIB),
    )
}

/// The game holds the cache open, so it is left alone while running.
fn game_running(s: &mut State) -> bool {
    let running = s.store.connection.game_running;
    if running {
        s.ui
            .toasts
            .error(words("dialog.config_json.close_vrchat_before_cleanup"));
    }
    running
}

pub(super) fn sweep(s: &mut State, _tx: &mut Tx) {
    let limit = config_model::sweep_limit_gb(&edited(data(s)));
    let max_bytes = limit.saturating_mul(1_073_741_824);
    let over = data(s).cache_bytes.is_some_and(|size| size > max_bytes);
    if data(s).cache_busy || (over && game_running(s)) {
        return;
    }
    data(s).cache_busy = true;
    s.backend.blocking(
        "app__sweep_cache",
        move |_host| Ok::<_, String>(asset_bundle_cache::sweep_cache_to_size(max_bytes).len()),
        |s, result, _tx| {
            data(s).cache_busy = false;
            match result {
                Ok(count) => {
                    s.ui.toasts.success(with(
                        "host.system_dialogs.toast.removed_value_cache_entries",
                        &[("value", &count.to_string())],
                    ));
                    refresh_size(s);
                }
                Err(error) => failed(s, "failed_to_sweep_asset_cache", &error),
            }
        },
    );
}

pub(super) fn ask_delete_cache(s: &mut State, _tx: &mut Tx) {
    if data(s).cache_busy || game_running(s) {
        return;
    }
    let size = size_words(data(s).cache_bytes);
    let detail = format!(
        "{}\n{}: {size}",
        words("confirm.clear_cache"),
        words("dialog.config_json.cache_size"),
    );
    let action = words("dialog.config_json.delete_cache");
    s.ui.confirm = Some(
        Confirm::new(words("confirm.title"), detail, action, |s, _tx| delete_cache(s)).danger(),
    );
}

fn delete_cache(s: &mut State) {
    data(s).cache_busy = true;
    s.backend.blocking(
        "app__delete_all_cache",
        |_host| asset_bundle_cache::delete_all_cache().map_err(|error| error.to_string()),
        |s, result, _tx| {
            data(s).cache_busy = false;
            match result {
                Ok(()) => s.ui.toasts.success(words("message.cache.deleted")),
                Err(error) => failed(s, "failed_to_delete_asset_cache", &error),
            }
            refresh_size(s);
        },
    );
}

pub(super) fn browse(s: &mut State, tx: &mut Tx, key: &'static str) {
    let start = config_model::text_of(&edited(data(s)), key);
    pick::open_folder(tx, &start, move |s, path, _tx| {
        if let Some(index) = FIELDS.iter().position(|field| *field == key) {
            data(s).edits[index] = TextEdit::new(path.to_string_lossy());
        }
    });
}

pub(super) fn save(s: &mut State, _tx: &mut Tx) {
    let form = data(s);
    if form.saving || !form.loaded {
        return;
    }
    let json = match config_model::serialize(&edited(form)) {
        Ok(json) => json,
        Err(error) => return failed(s, "failed_to_save_vrchat_configuration", &error),
    };
    data(s).saving = true;
    let has_cache = data(s).cache_bytes.is_some_and(|size| size > 0);
    s.backend.blocking(
        "app__vrchat_cache_location_would_change",
        move |_host| {
            let json = shell_actions::normalize_config_file_json(&json)
                .map_err(|error| error.to_string())?;
            let moved = has_cache
                && shell_actions::vrchat_cache_location_would_change(&json)
                    .map_err(|error| error.to_string())?;
            Ok::<_, String>((json, moved))
        },
        |s, result, _tx| match result {
            Ok((json, true)) => {
                data(s).saving = false;
                data(s).moving = Some(json);
            }
            Ok((json, false)) => write(s, json, false),
            Err(error) => {
                data(s).saving = false;
                failed(s, "failed_to_save_vrchat_configuration", &error);
            }
        },
    );
}

/// Answers where the old cache goes when the folder changed.
pub(super) fn move_cache(s: &mut State, clean: bool) {
    if clean && game_running(s) {
        return;
    }
    if let Some(json) = data(s).moving.take() {
        write(s, json, clean);
    }
}

fn write(s: &mut State, json: String, clean: bool) {
    data(s).saving = true;
    s.backend.blocking(
        "app__write_config_file",
        move |_host| {
            if clean {
                shell_actions::write_config_file_with_cache_cleanup(&json)
                    .map(|result| result.old_cache_cleanup_error)
                    .map_err(|error| error.to_string())
            } else {
                shell_actions::write_config_file(&json)
                    .map(|()| None)
                    .map_err(|error| error.to_string())
            }
        },
        |s, result, _tx| {
            data(s).saving = false;
            match result {
                Ok(cleanup) => {
                    if let Some(error) = cleanup {
                        s.ui.toasts.error(error);
                    }
                    s.ui
                        .toasts
                        .success(words("dialog.system.success.saved_vrchat_config"));
                    super::close(s);
                }
                Err(error) => failed(s, "failed_to_save_vrchat_configuration", &error),
            }
        },
    );
}
