//! Actions that change stored data: cleaning up a moved data directory,
//! importing from VRCX and deleting old avatar history.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rune::{El, Tx, row};
use rune_kit::{Button, ButtonVariant, Kit, Spinner};
use vrcx_0_runtime_host_desktop::{LegacyMigrationLifecycle, LegacyMigrationRequestMode};

use super::{Open, dialog};
use crate::features::settings::rows;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

const DATABASE: &str = "view.settings.advanced.advanced.database_cleanup";
const PERIODS: [&str; 4] = ["180", "365", "730", "all"];

#[derive(Debug, Clone, Default)]
pub struct Data {
    period: String,
    purging: bool,
}

fn data(s: &mut State) -> &mut Data {
    &mut s.features.settings.custom.advanced.maintenance
}

fn database(key: &str) -> String {
    i18n::display(&format!("{DATABASE}.{key}"))
}

#[must_use]
pub fn bytes_words(bytes: u64) -> String {
    let mut size = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        if size < 1024.0 {
            break;
        }
        size /= 1024.0;
        unit = next;
    }
    if unit == "B" { format!("{bytes} B") } else { format!("{size:.1} {unit}") }
}

pub fn ask_cleanup(s: &mut State, old: &str, bytes: u64, reload: fn(&mut State)) {
    let detail = i18n::display_with(
        "data_dir_migration.cleanup.confirm_description",
        &[("path", old), ("size", &bytes_words(bytes))],
    );
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("data_dir_migration.cleanup.confirm_title"),
            detail,
            i18n::display("data_dir_migration.cleanup.action"),
            move |s: &mut State, _tx| {
                s.backend.blocking(
                    "appCleanupMigratedDataDir",
                    |host| {
                        let report = host.data_dir().cleanup_migrated_data();
                        report.map(drop).map_err(|error| error.to_string())
                    },
                    move |s, result, _tx| {
                        reload(s);
                        match result {
                            Ok(()) => s.ui.toasts.success(i18n::display(
                                "data_dir_migration.cleanup.completed",
                            )),
                            Err(error) => s.ui.toasts.error(error),
                        }
                    },
                );
            },
        )
        .danger(),
    );
}

pub fn dismiss_cleanup(s: &mut State, reload: fn(&mut State)) {
    s.backend.blocking(
        "appDismissDataDirCleanup",
        |host| host.data_dir().dismiss_cleanup().map_err(|error| error.to_string()),
        move |s, result, _tx| {
            reload(s);
            match result {
                Ok(()) => {
                    s.ui.toasts.success(i18n::display("data_dir_migration.cleanup.dismissed"));
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

fn migration_failed(s: &mut State, error: &str) {
    s.ui.toasts.error(i18n::display_with(
        &format!("{DATABASE}.legacy_migration_failed"),
        &[("error", error)],
    ));
}

/// Whether there is a VRCX database to import, then asks.
pub fn check_legacy(s: &mut State, _tx: &mut Tx) {
    s.backend.call(
        "app__get_legacy_vrcx_force_migration_status",
        |host| async move {
            let status = host.legacy_migration().force_status().await;
            status.map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(status) if status.available => {
                let path = status.db_path.unwrap_or_else(|| r"%APPDATA%\VRCX".to_owned());
                s.ui.confirm = Some(
                    Confirm::new(
                        database("legacy_migration_confirm_title"),
                        i18n::display_with(
                            &format!("{DATABASE}.legacy_migration_confirm_description"),
                            &[("path", &path)],
                        ),
                        database("legacy_migration_confirm"),
                        |s: &mut State, _tx| migrate(s, false),
                    )
                    .danger(),
                );
            }
            Ok(status) => {
                let reason =
                    status.reason.unwrap_or_else(|| database("legacy_migration_not_available"));
                s.ui.toasts.error(reason);
            }
            Err(error) => migration_failed(s, &error),
        },
    );
}

/// The migration asks to restart from inside its own call; this remembers it.
#[derive(Default)]
struct Lifecycle {
    restart: AtomicBool,
}

impl LegacyMigrationLifecycle for Lifecycle {
    // The restart stops the services.
    fn stop_runtime_services(&self) {}

    fn request_restart(&self) {
        self.restart.store(true, Ordering::Release);
    }
}

/// Imports, asking first when VRCX is still running unless that was allowed.
fn migrate(s: &mut State, allow_running: bool) {
    s.backend.call(
        "app__request_legacy_vrcx_force_migration",
        move |host| async move {
            let runtime = host.legacy_migration();
            if !allow_running && runtime.is_legacy_vrcx_running() {
                return Ok(None);
            }
            let lifecycle = Arc::new(Lifecycle::default());
            runtime
                .request(LegacyMigrationRequestMode::Force, allow_running, lifecycle.clone())
                .await
                .map_err(|error| error.to_string())?;
            Ok::<_, String>(Some(lifecycle.restart.load(Ordering::Acquire)))
        },
        |s, result, tx| match result {
            Ok(None) => {
                s.ui.confirm = Some(
                    Confirm::new(
                        i18n::display("message.database.legacy_vrcx_running_title"),
                        i18n::display("message.database.legacy_vrcx_running_description"),
                        i18n::display("message.database.legacy_vrcx_force_migration"),
                        |s: &mut State, _tx| migrate(s, true),
                    )
                    .danger(),
                );
            }
            Ok(Some(true)) => crate::features::login::restart(s, tx),
            Ok(Some(false)) => {
                s.ui.toasts.info(database("legacy_migration_restart_manually"));
            }
            Err(error) => migration_failed(s, &error),
        },
    );
}

/// The time before which avatar history is deleted, as React writes it.
fn cutoff(period: &str, now: chrono::DateTime<chrono::Utc>) -> Option<String> {
    let days: i64 = period.parse().ok()?;
    let before = now - chrono::Duration::days(days);
    Some(before.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

fn chosen_period(data: &Data) -> &str {
    if data.period.is_empty() { PERIODS[0] } else { &data.period }
}

fn purge_now(s: &mut State, _tx: &mut Tx) {
    if data(s).purging {
        return;
    }
    let before = cutoff(chosen_period(data(s)), chrono::Utc::now());
    data(s).purging = true;
    s.backend.blocking(
        "appAvatarFeedHistoryCleanup",
        move |host| {
            let outcome = host.local_data().cleanup_avatar_feed_history(before);
            let outcome = outcome.map_err(|error| error.to_string())?;
            serde_json::to_value(outcome).map_err(|error| error.to_string())
        },
        |s, result, _tx| {
            data(s).purging = false;
            match result {
                Ok(outcome) => {
                    s.features.settings.custom.open = Open::None;
                    s.ui.open = None;
                    if outcome["status"] == "optimizationFailed" {
                        let error = outcome["optimizationError"].as_str().unwrap_or_default();
                        s.ui.toasts.error(i18n::display_with(
                            &format!("{DATABASE}.purge_optimization_failed"),
                            &[("error", error)],
                        ));
                        return;
                    }
                    s.ui.toasts.success(database("purge_complete"));
                    restart_after_reading(s);
                }
                Err(error) => s.ui.toasts.error(i18n::display_with(
                    &format!("{DATABASE}.purge_failed"),
                    &[("error", &error)],
                )),
            }
        },
    );
}

/// Restarts once the message has had time to be read.
fn restart_after_reading(s: &mut State) {
    s.backend.call(
        "app__restart_application",
        |_host| async {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            Ok::<_, String>(())
        },
        |s, _result, tx| crate::features::login::restart(s, tx),
    );
}

pub fn purge(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.settings.custom.advanced.maintenance;
    let mut popups = Vec::new();
    let label = database("purge_older_than");
    let items = PERIODS
        .iter()
        .map(|period| ((*period).to_owned(), database(&format!("purge_option_{period}"))))
        .collect();
    let picker = rows::select(
        k,
        s,
        &mut popups,
        "purge-period",
        &label,
        items,
        chosen_period(data),
        |s, period, _tx| self::data(s).period = period,
    );
    let button = if data.purging {
        Spinner::new().build(k)
    } else {
        Button::new(database("purge_confirm_button"))
            .variant(ButtonVariant::Danger)
            .on_press_tx(purge_now)
            .build(k)
            .key("purge-confirm")
    };
    let body = vec![
        rows::note(k, &database("purge_confirm_alert")),
        rows::note(k, &database("purge_confirm_description_1")),
        rows::note(k, &database("purge_confirm_description_2")),
        rows::note(k, &database("purge_confirm_description_3")),
        row()
            .w_full()
            .gap(12.0)
            .items_center()
            .child(rune::text(label).font(k.ty.ui).color(k.c.text_base).grow(1.0))
            .child(picker),
        row().w_full().child(rune::spacer()).child(button),
    ];
    dialog(k, layer, "settings-purge", database("purge_confirm_title"), 460.0, body);
    layer.append(&mut popups);
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn a_period_becomes_a_cutoff_and_all_has_none() {
        let now = chrono::Utc.with_ymd_and_hms(2026, 7, 1, 12, 0, 0).unwrap();
        assert_eq!(cutoff("180", now).as_deref(), Some("2026-01-02T12:00:00.000Z"));
        assert_eq!(cutoff("all", now), None);
    }

    #[test]
    fn sizes_are_shown_in_the_largest_unit() {
        assert_eq!(bytes_words(12), "12 B");
        assert_eq!(bytes_words(1536), "1.5 KB");
        assert_eq!(bytes_words(3 * 1024 * 1024 * 1024), "3.0 GB");
    }
}
