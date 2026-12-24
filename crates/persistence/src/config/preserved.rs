use std::path::Path;

use vrcx_0_store_fjall::repos::ConfigRepo;
use vrcx_0_store_fjall::{is_sqlite_file, read_sqlite_config_value, write_sqlite_configs, FjallStore};

use crate::database::fjall_path_for;

const CLIENT_ERROR_CURSOR_KEY: &str = "config:vrcx_telemetryclienterrorcursor";
const PRESERVED_CONFIG_KEYS: [&str; 2] =
    ["config:vrcx_telemetryinstallid", CLIENT_ERROR_CURSOR_KEY];

pub(crate) fn read_preserved_config(db_file: &Path) -> Vec<(String, String)> {
    let fjall_dir = fjall_path_for(db_file);
    if fjall_dir.is_dir() {
        match FjallStore::open(&fjall_dir) {
            Ok(store) => {
                let repo = ConfigRepo::new(&store);
                return PRESERVED_CONFIG_KEYS
                    .iter()
                    .filter_map(|key| {
                        repo.get_raw(key)
                            .ok()
                            .flatten()
                            .map(|value| ((*key).to_string(), value))
                    })
                    .collect();
            }
            Err(error) => {
                tracing::warn!(error = %error, "failed to read config preserved across database replacement");
                return Vec::new();
            }
        }
    }
    if is_sqlite_file(db_file) {
        return PRESERVED_CONFIG_KEYS
            .iter()
            .filter_map(|key| {
                read_sqlite_config_value(db_file, key)
                    .ok()
                    .flatten()
                    .map(|value| ((*key).to_string(), value))
            })
            .collect();
    }
    Vec::new()
}

pub(crate) fn write_preserved_config(db_file: &Path, entries: &[(String, String)]) {
    write_entries(db_file, entries, true);
}

pub(crate) fn merge_preserved_config_into_restore(db_file: &Path, entries: &[(String, String)]) {
    let (cursor, carried_by_backup): (Vec<_>, Vec<_>) = entries
        .iter()
        .cloned()
        .partition(|(key, _)| key == CLIENT_ERROR_CURSOR_KEY);
    write_entries(db_file, &carried_by_backup, false);
    write_entries(db_file, &cursor, true);
}

fn write_entries(db_file: &Path, entries: &[(String, String)], replace: bool) {
    if entries.is_empty() {
        return;
    }
    if is_sqlite_file(db_file) {
        if let Err(error) = write_sqlite_configs(db_file, entries, replace) {
            tracing::warn!(error = %error, "failed to carry config across legacy sqlite replacement");
        }
        return;
    }
    let fjall_dir = fjall_path_for(db_file);
    let result = FjallStore::open(&fjall_dir).and_then(|store| {
        let repo = ConfigRepo::new(&store);
        for (key, value) in entries {
            if replace || repo.get_raw(key)?.is_none() {
                repo.set_raw(key, value)?;
            }
        }
        Ok(())
    });
    if let Err(error) = result {
        tracing::warn!(error = %error, "failed to carry config across database replacement");
    }
}
