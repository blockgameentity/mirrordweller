//! What the recorder reports about itself, and what that means to the user.

use serde::Deserialize;

pub(super) const SETUP_STEPS: u8 = 4;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Settings {
    pub address: Option<String>,
    pub saved_credentials_available: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Session {
    pub state: String,
    pub methods: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct DeviceLogin {
    pub state: String,
    pub verification_url: String,
    pub expires_at: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Status {
    pub logger_version: String,
    pub protocol_version: u32,
    pub started_at: i64,
    pub server_time: i64,
    pub session: Session,
    pub account_id: Option<String>,
    pub last_error: Option<String>,
    pub storage_error: Option<String>,
    pub unsynced_frames: u64,
    pub oldest_unsynced_at: Option<i64>,
    pub newest_unsynced_at: Option<i64>,
    pub last_pull_at: Option<i64>,
    pub database_bytes: u64,
    pub available_bytes: Option<u64>,
    pub dropped_unsynced_frames: u64,
    pub dropped_after_password_change: u64,
    pub webhook_configured: bool,
    pub webhook_target: Option<String>,
    pub webhook_format: Option<String>,
    pub last_webhook_at: Option<i64>,
    pub last_webhook_ok: Option<bool>,
    pub device_login: Option<DeviceLogin>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Probe {
    pub state: String,
    pub message: String,
    pub status: Option<Status>,
}

impl Probe {
    pub(super) fn connected(&self) -> Option<&Status> {
        self.status.as_ref().filter(|_| self.state == "connected")
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SyncEvent {
    pub state: String,
    pub frames: u32,
    pub inserted: u32,
    pub skipped: u32,
    pub message: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Backfill {
    pub at: i64,
    pub inserted: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct History {
    pub total: u64,
    pub recent: Vec<Backfill>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Level {
    Ok,
    Warning,
    Error,
}

/// The one line that says whether records are being kept.
pub(super) fn health(probe: &Probe, me: &str) -> Option<(Level, &'static str)> {
    let failure = match probe.state.as_str() {
        "unreachable" => Some((Level::Error, "offline_record.health.unreachable")),
        "unauthorized" => Some((Level::Error, "offline_record.health.unauthorized")),
        "clientTooOld" => Some((Level::Error, "offline_record.health.client_too_old")),
        "loggerTooOld" => Some((Level::Error, "offline_record.health.logger_too_old")),
        "badResponse" => Some((Level::Warning, "offline_record.health.bad_response")),
        "betaRecorder" => Some((Level::Error, "offline_record.health.beta_recorder")),
        _ => None,
    };
    if failure.is_some() {
        return failure;
    }
    let status = probe.connected()?;
    let session = status.session.state.as_str();
    let other = status.account_id.as_deref().is_some_and(|id| !me.is_empty() && id != me);
    if session != "noCredentials" && other {
        return Some((Level::Warning, "offline_record.health.account_mismatch"));
    }
    match session {
        "recording" => Some((Level::Ok, "offline_record.health.recording")),
        "loggingIn" => Some((Level::Warning, "offline_record.health.logging_in")),
        "reconnecting" => Some((Level::Warning, "offline_record.health.reconnecting")),
        "awaitingTwoFactor" => Some((Level::Error, "offline_record.health.two_factor")),
        "noCredentials" => Some((Level::Error, "offline_record.health.no_credentials")),
        "loginFailed" => Some((Level::Error, "offline_record.health.login_failed")),
        _ => None,
    }
}

/// The setup step still open, or `None` once the recorder has what it needs.
pub(super) fn setup_step(
    settings: &Settings,
    backup_ready: bool,
    status: Option<&Status>,
) -> Option<u8> {
    if settings.address.as_deref().unwrap_or_default().is_empty() {
        return Some(if backup_ready { 2 } else { 1 });
    }
    let session = status.map(|status| status.session.state.as_str());
    matches!(session, Some("noCredentials" | "loginFailed" | "awaitingTwoFactor")).then_some(4)
}

/// The locale key of an error code.
pub(super) fn error_key(code: &str) -> &'static str {
    match code {
        "notConfigured" => "offline_record.error.not_configured",
        "notSignedIn" => "offline_record.error.not_signed_in",
        "syncInProgress" => "offline_record.error.sync_in_progress",
        "notPresent" => "offline_record.error.not_present",
        "noSavedCredentials" => "offline_record.error.no_saved_credentials",
        "loggerTooOld" => "offline_record.health.logger_too_old",
        "betaRecorder" => "offline_record.health.beta_recorder",
        "backupRequired" => "offline_record.error.backup_required",
        "accountMismatch" => "offline_record.error.account_mismatch",
        "invalidAddress" => "offline_record.error.invalid_address",
        "invalidPassword" => "offline_record.error.invalid_password",
        "unreachable" => "offline_record.health.unreachable",
        "unauthorized" => "offline_record.health.unauthorized",
        "clientTooOld" => "offline_record.health.client_too_old",
        "rejected" => "offline_record.error.rejected",
        "badResponse" => "offline_record.health.bad_response",
        "storage" => "offline_record.error.storage",
        _ => "offline_record.action_failed",
    }
}

pub(super) fn guide_url(language: &str) -> String {
    let file = match language {
        "zh-CN" => "recorder.zh-CN.md",
        "zh-TW" => "recorder.zh-Hant.md",
        "ja" => "recorder.ja-JP.md",
        "ko" => "recorder.ko-KR.md",
        _ => "recorder.md",
    };
    format!("https://github.com/Map1en/VRCX-0/blob/master/guides/{file}")
}
