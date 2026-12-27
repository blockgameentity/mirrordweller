//! The advanced category: where data lives, what is kept, diagnostics, and
//! bringing data over.

use rune::{El, Tx, col, text};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::Value;

use super::{Open, deeplink, import, maintenance};
use crate::features::settings::rows;
use crate::i18n;
use crate::settingsmanifest::Entry;
use crate::state::State;

/// The tables whose row counts are shown, with their names.
const TABLES: [(&str, &str); 12] = [
    ("gps", "gps"),
    ("status", "status"),
    ("bio", "bio"),
    ("avatar", "avatar"),
    ("onlineOffline", "online_offline"),
    ("friendLogHistory", "friend_log_history"),
    ("notification", "notification"),
    ("location", "location"),
    ("joinLeave", "join_leave"),
    ("portalSpawn", "portal_spawn"),
    ("videoPlay", "video_play"),
    ("event", "event"),
];
const RETENTION: [i64; 6] = [-1, 7, 30, 90, 365, 0];
const PREFIX: &str = "view.settings.advanced.advanced_ui";

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub import: import::Data,
    pub maintenance: maintenance::Data,
    dir: Option<Value>,
    retention: Option<i64>,
    deep_link: Option<bool>,
    sizes: Option<Value>,
    online: Option<u64>,
    instances: Option<u64>,
    loading: Option<&'static str>,
}

fn data(s: &mut State) -> &mut Data {
    &mut s.features.settings.custom.advanced
}

fn words(key: &str) -> String {
    i18n::display(&format!("{PREFIX}.{key}"))
}

pub fn load(s: &mut State) {
    load_data_dir(s);
    s.backend.blocking(
        "appBrowseHistoryRetentionDaysGet",
        |host| {
            host.local_data()
                .browse_history_retention_days_get()
                .map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            data(s).retention = result.ok();
        },
    );
    s.backend.blocking(
        "appDeepLinkRegistrationStatus",
        |_host| Ok::<_, String>(deeplink::status()),
        |s, result, _tx| data(s).deep_link = result.ok().flatten(),
    );
}

fn load_data_dir(s: &mut State) {
    s.backend.blocking(
        "appGetAppDataDirState",
        |host| {
            let state = host.data_dir().state().map_err(|error| error.to_string())?;
            serde_json::to_value(state).map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(state) => data(s).dir = Some(state),
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn set_retention(s: &mut State, days: i64) {
    let previous = data(s).retention.replace(days);
    s.backend.blocking(
        "appBrowseHistoryRetentionDaysSet",
        move |host| {
            host.local_data()
                .browse_history_retention_days_set(days)
                .map_err(|error| error.to_string())
        },
        move |s, result, _tx| {
            if result.is_err() {
                data(s).retention = previous;
                s.ui.toasts.error(i18n::display("browse_history.retention.update_failed"));
            }
        },
    );
}

fn repair_links(s: &mut State, _tx: &mut Tx) {
    s.backend.blocking(
        "appDeepLinkRegistrationRepair",
        |_host| {
            deeplink::repair()?;
            Ok::<_, String>(deeplink::status())
        },
        |s, result, _tx| match result {
            Ok(status) => {
                data(s).deep_link = status;
                if status == Some(true) {
                    s.ui.toasts.success(words("behavior.deep_link_repair_success"));
                } else {
                    s.ui.toasts.error(words("behavior.deep_link_repair_failed"));
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

fn load_sizes(s: &mut State) {
    let user_id = s.store.me().to_owned();
    data(s).loading = Some("tables");
    s.backend.blocking(
        "appDatabaseMaintenanceTableSizesGet",
        move |host| {
            let sizes = host
                .local_data()
                .maintenance_table_sizes(user_id)
                .map_err(|error| error.to_string())?;
            serde_json::to_value(sizes).map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            data(s).loading = None;
            match result {
                Ok(sizes) => data(s).sizes = Some(sizes),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// The JSON body of a VRChat answer, which may still be text.
fn body(response: &Value) -> Value {
    let body = [&response["json"], &response["data"]]
        .into_iter()
        .find(|value| !value.is_null())
        .cloned()
        .unwrap_or_default();
    body.as_str()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or(body)
}

fn load_online(s: &mut State) {
    data(s).loading = Some("online");
    s.backend.call(
        "app__vrchat_auth_visits_get",
        |host| async move {
            let remote = host.vrchat_remote();
            let visits = remote.visits().await.map_err(|error| error.to_string())?;
            let visits = serde_json::to_value(visits).map_err(|error| error.to_string())?;
            // The instance count is extra; the visits stand without it.
            let instances = remote
                .instance_count()
                .await
                .ok()
                .and_then(|response| serde_json::to_value(response).ok());
            Ok::<_, String>((visits, instances))
        },
        |s, result, _tx| {
            data(s).loading = None;
            match result {
                Ok((visits, instances)) => {
                    let data = data(s);
                    data.online = body(&visits).as_u64();
                    data.instances =
                        instances.and_then(|response| body(&response)["instances"].as_u64());
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

fn retention_words(days: i64) -> String {
    match days {
        -1 => i18n::display("browse_history.retention.off"),
        0 => i18n::display("browse_history.retention.forever"),
        _ => i18n::display_with("browse_history.retention.days", &[("count", &days.to_string())]),
    }
}

/// Asks for numbers that are only counted when somebody wants them.
fn ask(s: &State, k: &Kit, key: &'static str, label: &str, known: bool, run: fn(&mut State)) -> El {
    if s.features.settings.custom.advanced.loading == Some(key) {
        return rune_kit::Spinner::new().build(k);
    }
    let words = if known { "common.actions.refresh" } else { "common.actions.show_secret" };
    rows::button(k, label, &i18n::display(words), move |s, _tx| {
        if data(s).loading.is_none() {
            run(s);
        }
    })
}

#[must_use]
pub fn row(s: &State, k: &Kit, layer: &mut Vec<El>, entry: &Entry) -> Option<El> {
    let data = &s.features.settings.custom.advanced;
    let mut label = i18n::display(entry.label_key);
    let mut detail = entry.description_key.map(i18n::display);
    let control = match entry.id {
        "advanced.storage.data-location" => {
            let dir = data.dir.as_ref();
            let source = dir
                .and_then(|dir| dir["source"].as_str())
                .map_or_else(
                    || i18n::display("common.loading"),
                    |source| {
                        i18n::display(&format!(
                            "view.settings.advanced.advanced.data_directory.source_{source}"
                        ))
                    },
                );
            let path = dir.and_then(|dir| dir["currentDir"].as_str()).unwrap_or_default();
            detail = Some(format!(
                "{}\n{path}",
                i18n::display_with(
                    "view.settings.advanced.advanced.data_directory.description",
                    &[("source", &source)],
                )
            ));
            rows::button(k, "data-dir-change", &words("storage.change_folder"), |s, _tx| {
                s.ui.open = Some("maintenance:data-dir".into());
            })
        }
        "advanced.storage.browse-history-retention" => {
            let current = data.retention?;
            label = i18n::display("browse_history.retention.label");
            let items =
                RETENTION.iter().map(|days| (days.to_string(), retention_words(*days))).collect();
            rows::select(k, s, layer, "retention", &label, items, &current.to_string(), |s, value, _tx| {
                if let Ok(days) = value.parse() {
                    set_retention(s, days);
                }
            })
        }
        "advanced.troubleshooting.deep-link-registration" => {
            // Nothing is there to fix while they open here.
            if data.deep_link? {
                detail = Some(words("behavior.deep_link_registered"));
                rune::el()
            } else {
                detail = Some(words("behavior.deep_link_not_registered"));
                rows::button(k, "deep-link-repair", &words("behavior.deep_link_repair"), repair_links)
            }
        }
        "advanced.troubleshooting.database-usage" => {
            ask(s, k, "tables", "refresh-tables", data.sizes.is_some(), load_sizes)
        }
        "advanced.troubleshooting.online-users" => {
            let count = |key: &str, value: u64| {
                let words = i18n::display_with(key, &[("count", &value.to_string())]);
                text(words).font(k.ty.small).color(k.c.text_muted)
            };
            let online = data.online.map(|n| count("view.profile.game_info.user_online", n));
            let instances =
                data.instances.map(|n| count("view.profile.game_info.instances_active", n));
            let button = ask(s, k, "online", "refresh-online", data.online.is_some(), load_online);
            rows::controls(online.into_iter().chain(instances).chain([button]))
        }
        "advanced.troubleshooting.vrchat-config" => rows::button(
            k,
            "vrchat-config",
            &words("troubleshooting.view_config"),
            |s, _tx| s.ui.open = Some("maintenance:vrchat-config".into()),
        ),
        "advanced.import-recovery.import-from-vrcx" => rows::button(
            k,
            "import-vrcx",
            &words("import_recovery.review"),
            maintenance::check_legacy,
        ),
        "advanced.import-recovery.gamelog-import" => rows::button(
            k,
            "import-gamelog",
            &words("import_recovery.game_log.select"),
            import::choose,
        ),
        "advanced.storage.purge-avatar-history" => Button::new(words("danger.delete"))
            .variant(ButtonVariant::Danger)
            .on_press(|s: &mut State| s.features.settings.custom.open = Open::Purge)
            .build(k)
            .key("purge-open"),
        _ => return None,
    };
    Some(rows::line(k, s, entry.id, &label, detail.as_deref(), control))
}

/// Notices about the data directory, below the storage rows.
#[must_use]
pub fn storage_extra(s: &State, k: &Kit) -> Vec<El> {
    let Some(dir) = &s.features.settings.custom.advanced.dir else { return Vec::new() };
    let mut extra = Vec::new();
    let notice = |key: &str| rows::note(k, &i18n::display(key)).px(if crate::ui::phone() { 8.0 } else { 12.0 }).py(8.0);
    if dir["cliOverride"] == true {
        extra.push(notice("view.settings.advanced.advanced.data_directory.cli_override"));
    } else if dir["pendingMigration"] == true {
        extra.push(notice("data_dir_migration.completed_title"));
        extra.push(notice("data_dir_migration.completed_description"));
    }
    let pending = &dir["cleanupPending"];
    let Some(old) = pending["oldDir"].as_str() else { return extra };
    let bytes = pending["bytes"].as_u64().unwrap_or_default();
    let words = i18n::display_with(
        "data_dir_migration.cleanup.settings_description",
        &[("path", old), ("size", &crate::bytes::format_bytes(bytes as f64))],
    );
    extra.push(notice("data_dir_migration.cleanup.settings_title"));
    extra.push(rows::note(k, &words).px(12.0).py(8.0));
    let mut buttons = rune::row().w_full().px(12.0).py(6.0).gap(8.0);
    let (old, label) = (old.to_owned(), i18n::display("data_dir_migration.cleanup.action"));
    buttons = buttons.child(rows::button(k, "data-dir-cleanup", &label, move |s, _tx| {
        maintenance::ask_cleanup(s, &old, bytes, load_data_dir);
    }));
    if pending["dismissed"] != true {
        let label = i18n::display("data_dir_migration.cleanup.dismiss");
        buttons = buttons.child(rows::button(k, "data-dir-dismiss", &label, |s, _tx| {
            maintenance::dismiss_cleanup(s, load_data_dir);
        }));
    }
    extra.push(buttons);
    extra
}

/// The row counts, once asked for.
#[must_use]
pub fn troubleshooting_extra(s: &State, k: &Kit) -> Vec<El> {
    let Some(sizes) = &s.features.settings.custom.advanced.sizes else { return Vec::new() };
    let lines = TABLES.iter().map(|(field, name)| {
        let label =
            i18n::display(&format!("view.settings.advanced.advanced.sqlite_table_size.{name}"));
        rune::row()
            .key(format!("table:{name}"))
            .w_full()
            .gap(12.0)
            .child(text(label).font(k.ty.small).color(k.c.text_muted).grow(1.0))
            .child(text(sizes[*field].to_string()).font(k.ty.small).color(k.c.text_base))
    });
    vec![col().key("table-sizes").w_full().px(12.0).py(8.0).gap(2.0).children(lines)]
}

/// Profile backup and restore sit with the other ways of moving data.
#[must_use]
pub fn recovery_extra(s: &State, k: &Kit) -> Vec<El> {
    let backup = rows::button(
        k,
        "profile-backup",
        &i18n::display("common.actions.open"),
        |s, _tx| s.ui.open = Some("maintenance:profile-backup".into()),
    );
    let label = i18n::display("profile_backup.header");
    let detail = i18n::display("profile_backup.tools_description");
    vec![rows::line(k, s, "advanced.import-recovery.backup", &label, Some(&detail), backup)]
}
