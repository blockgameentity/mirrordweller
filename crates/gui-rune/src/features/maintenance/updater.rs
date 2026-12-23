//! App updates: checking, changing channel, installing and saying that one is
//! there.

use rune::Tx;
use serde_json::{Value, json};

use super::changelog_model::Version;
use super::common::{self, str_at, words, with};
use super::notice::{self, Notice};
use crate::state::State;

pub(super) const RELEASES_PAGE: &str = "https://github.com/Map1en/VRCX-0/releases";
/// How long the news of an update stays on screen.
const NEWS_LIFE: std::time::Duration = std::time::Duration::from_secs(12);
/// How long a background download runs before it is worth mentioning.
const QUIET_MINUTES: i64 = 30;

/// Builds that may not look for updates: all, until Rune releases exist.
pub(super) fn check_disabled() -> bool {
    crate::release::updates_off()
}

/// Preview builds point at the download instead of replacing themselves.
pub(super) fn preview_build() -> bool {
    matches!(
        option_env!("VRCX_0_BUILD_LABEL").map(str::trim),
        Some("preview" | "test")
    )
}

pub(super) fn current_channel() -> &'static str {
    Version::parse(crate::VERSION).map_or("stable", |version| version.channel())
}

#[derive(Debug, Clone, Default)]
pub(super) struct Updater {
    /// The channel picked in the dialog, when not the running one.
    pub channel: Option<&'static str>,
    pub release: Option<Value>,
    pub newer: bool,
    pub loading: bool,
    pub detail: String,
    pub installing: bool,
    /// The newest download state the runtime reported.
    pub download: Value,
    /// The update the background check last found.
    latest: Value,
    available: bool,
    generation: u64,
}

fn data(s: &mut State) -> &mut Updater {
    &mut s.features.maintenance.updater
}

pub(super) fn selected(updater: &Updater) -> &'static str {
    updater.channel.unwrap_or_else(current_channel)
}

pub(super) fn switching(updater: &Updater) -> bool {
    selected(updater) != current_channel()
}

pub(super) fn downloading(updater: &Updater) -> bool {
    updater.installing || str_at(&updater.download, "phase") == "downloading"
}

/// Whether the shown release can be installed from here.
pub(super) fn installable(updater: &Updater) -> bool {
    !preview_build()
        && updater.release.as_ref().is_some_and(|release| release["updaterType"] == "tauri")
}

pub(super) fn can_install(updater: &Updater) -> bool {
    installable(updater)
        && (updater.newer || switching(updater))
        && !updater.loading
        && !downloading(updater)
}

pub(super) fn load(s: &mut State) {
    if !data(s).installing {
        data(s).channel = None;
    }
    check(s);
}

pub(super) fn choose_channel(s: &mut State, channel: &str) {
    let channel = if channel == "beta" { "beta" } else { "stable" };
    let updater = data(s);
    if updater.installing || selected(updater) == channel {
        return;
    }
    updater.channel = Some(channel);
    check(s);
}

fn check(s: &mut State) {
    if check_disabled() {
        return;
    }
    s.backend.blocking(
        "app__app_update_download_status_get",
        |host| common::json(Ok::<_, String>(host.app_update_download_status())),
        |s, result, _tx| {
            if let Ok(status) = result {
                data(s).download = status;
            }
        },
    );
    let updater = data(s);
    updater.generation += 1;
    updater.loading = true;
    updater.release = None;
    updater.newer = false;
    updater.detail = words("message.vrcx_updater.checking_update_state");
    let generation = updater.generation;
    let switching = switching(updater);
    let channel = selected(updater);
    if switching {
        s.backend.call(
            "app__app_update_release_get",
            move |host| async move {
                let channel =
                    serde_json::from_value(json!(channel)).map_err(|error| error.to_string())?;
                common::json(host.latest_app_update_release_for_channel(channel).await)
            },
            move |s, result, _tx| {
                let snapshot = result.map(|release| json!({ "release": release }));
                checked(s, generation, snapshot);
            },
        );
    } else {
        s.backend.call(
            "app__app_update_check_run",
            |host| async move {
                common::json(Ok::<_, String>(host.check_for_app_update().await))
            },
            move |s, result, _tx| checked(s, generation, result),
        );
    }
}

fn checked(s: &mut State, generation: u64, result: Result<Value, String>) {
    let updater = data(s);
    if updater.generation != generation {
        return;
    }
    updater.loading = false;
    let failed = words("message.vrcx_updater.failed_to_load_update_releases");
    let snapshot = match result {
        Ok(snapshot) => snapshot,
        Err(error) => {
            updater.detail = format!("{failed} {error}");
            return;
        }
    };
    if let Some(error) = snapshot["error"].as_str() {
        updater.detail = format!("{failed} {error}");
        return;
    }
    let switched = switching(updater);
    updater.newer = !switched && snapshot["hasAvailableUpdate"] == true;
    updater.release = Some(snapshot["release"].clone()).filter(|release| !release.is_null());
    updater.detail = if updater.release.is_some() {
        String::new()
    } else if switched {
        words("dialog.vrcx_updater.channel.no_release")
    } else if preview_build() {
        words("message.vrcx_updater.no_releases_found")
    } else {
        words("message.vrcx_updater.no_downloadable_releases_found")
    };
}

pub(super) fn install(s: &mut State, _tx: &mut Tx) {
    if !can_install(data(s)) {
        return;
    }
    let Some(release) = data(s).release.clone() else { return };
    start(s, str_at(&release, "canonicalVersion").to_owned());
}

fn start(s: &mut State, version: String) {
    if !super::may_exit(s) {
        return;
    }
    let updater = data(s);
    if updater.installing {
        return;
    }
    updater.installing = true;
    updater.detail = with("host.system_dialogs.dynamic.downloading_value", &[("value", &version)]);
    s.backend.call(
        "app__app_update_install_confirm",
        move |host| async move { common::json(host.install_app_update(&version).await) },
        |s, result, tx| {
            data(s).installing = false;
            match result {
                Ok(_) => crate::features::login::restart(s, tx),
                Err(error) => {
                    let failed = words("message.vrcx_updater.failed_install");
                    data(s).detail = format!("{failed} {error}");
                    data(s).download = Value::Null;
                    s.ui.toasts.error(format!("{failed} {error}"));
                }
            }
        },
    );
}

pub(super) fn open_release_page(s: &mut State, tx: &mut Tx) {
    let page = data(s)
        .release
        .as_ref()
        .map(|release| str_at(release, "htmlUrl").to_owned())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| RELEASES_PAGE.to_owned());
    common::open_url(s, tx, &page);
}

/// "Update" on the card: installs when it can, else shows the dialog.
pub(super) fn from_notice(s: &mut State, tx: &mut Tx) {
    let latest = data(s).latest.clone();
    s.features.maintenance.notices.remove(notice::UPDATE);
    if latest["updaterType"] == "tauri" && !preview_build() {
        start(s, str_at(&latest, "canonicalVersion").to_owned());
    } else {
        let page = str_at(&latest, "htmlUrl");
        let page = if page.is_empty() { RELEASES_PAGE } else { page };
        common::open_url(s, tx, page);
    }
}

pub(super) fn apply_status(s: &mut State, status: &Value) {
    let updater = data(s);
    updater.available = status["hasAvailableUpdate"] == true;
    if !status["release"].is_null() {
        updater.latest = status["release"].clone();
    }
    offer(s, chrono::Utc::now());
}

pub(super) fn apply_download(s: &mut State, progress: &Value) {
    data(s).download = progress.clone();
    offer(s, chrono::Utc::now());
}

/// Shows or withdraws the card. An update that installs itself stays quiet
/// until it is downloaded or has taken a long while.
pub(super) fn offer(s: &mut State, now: chrono::DateTime<chrono::Utc>) {
    let updater = &s.features.maintenance.updater;
    let version = str_at(&updater.latest, "canonicalVersion").to_owned();
    let phase = str_at(&updater.download, "phase");
    let slow = phase == "downloading"
        && chrono::DateTime::parse_from_rfc3339(str_at(&updater.download, "startedAt"))
            .is_ok_and(|at| {
                now.signed_duration_since(at) >= chrono::Duration::minutes(QUIET_MINUTES)
            });
    let visible = updater.latest["updaterType"] != "tauri"
        || matches!(phase, "downloaded" | "installing" | "error")
        || slow;
    if !updater.available || version.is_empty() || !visible {
        s.features.maintenance.notices.remove(notice::UPDATE);
        return;
    }
    let ready = phase == "downloaded" && str_at(&updater.download, "version") == version;
    // A dismissed card only returns when there is something new to say.
    let news = Notice::Update { version, ready };
    if s.features.maintenance.startup.offered.as_ref() != Some(&news) {
        s.features.maintenance.startup.offered = Some(news.clone());
        match &news {
            // The top bar keeps saying so; a card would cover the page for good.
            Notice::Update { version, ready: false } => {
                let title = format!(
                    "{} · {}",
                    words("service.background_maintenance.label.vrcx_update_available"),
                    super::changelog::display_version(version),
                );
                s.features.maintenance.notices.remove(notice::UPDATE);
                s.ui.toasts.action(title, words("nav_menu.update"), NEWS_LIFE, from_notice);
            }
            _ => s.features.maintenance.notices.show(news),
        }
    }
}

/// The runtime replaced the app; the new copy has to start.
pub(super) fn installed(s: &mut State, payload: &Value, tx: &mut Tx) {
    let updater = data(s);
    updater.available = false;
    updater.latest = Value::Null;
    updater.download = Value::Null;
    s.features.maintenance.notices.remove(notice::UPDATE);
    let version = str_at(payload, "version");
    s.ui.toasts.success(with("dialog.vrcx_updater.ready_for_update", &[("value", version)]));
    crate::features::login::restart(s, tx);
}
