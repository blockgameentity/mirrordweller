//! What can be set before signing in: language and proxy
//! (`ProxySettingsDialog.tsx`, `preferencesService.ts`), and what
//! the other settings cards hold.

use rune::{TextEdit, Tx};
use vrcx_0_contracts::{ConfigWriteEntry, ProfileRestoreValidation};

use super::auto;
use super::transfer::restart;
use crate::i18n;
use crate::state::State;

const LANGUAGE_KEY: &str = "config:vrcx_applanguage";
const PROXY_SERVER_KEY: &str = "VRCX_ProxyServer";
const PROXY_ENABLED_KEY: &str = "VRCX_ProxyEnabled";

#[derive(Debug, Clone, Default)]
pub struct Proxy {
    pub open: bool,
    pub enabled: bool,
    pub server: TextEdit,
    pub saving: bool,
    pub testing: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Migration {
    #[default]
    Closed,
    Checking,
    /// Why it cannot run.
    Unavailable(String),
    Confirm {
        path: String,
    },
    /// VRCX is still open.
    VrcxRunning,
    Working,
}

#[derive(Debug, Clone, Default)]
pub enum Restore {
    #[default]
    Closed,
    Validating {
        percent: Option<u8>,
        phase: String,
    },
    Confirm(Box<ProfileRestoreValidation>),
    Preparing {
        percent: Option<u8>,
        phase: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub proxy: Proxy,
    pub migration: Migration,
    pub restore: Restore,
}

/// Applies the saved language and reads the proxy settings.
pub(super) fn load(s: &mut State, _tx: &mut Tx) {
    s.backend.blocking(
        "app_config_list_values",
        |host| {
            Ok::<_, String>((
                host.config_string("appLanguage", ""),
                host.storage_get(PROXY_SERVER_KEY).unwrap_or_default(),
                host.storage_get(PROXY_ENABLED_KEY).as_deref() == Some("true"),
            ))
        },
        |s, result, _tx| {
            let Ok((language, server, enabled)) = result else {
                return;
            };
            let saved = language.trim();
            let system = std::env::var("LC_ALL")
                .or_else(|_| std::env::var("LC_MESSAGES"))
                .or_else(|_| std::env::var("LANG"))
                .unwrap_or_default();
            i18n::set_language(language_code(if saved.is_empty() {
                &system
            } else {
                saved
            }));
            let proxy = &mut s.features.login.settings.proxy;
            proxy.server = TextEdit::new(server);
            proxy.enabled = enabled;
        },
    );
    // The server status alert shows before the first periodic event arrives.
    s.backend.call(
        "app_vrc_status_refresh",
        |host| async move { host.refresh_vrc_status().await },
        |s, result, _tx| {
            if let Ok(status) = result {
                s.store.connection.indicator = status.indicator;
                s.store.connection.summary = if status.summary.is_empty() {
                    status.status
                } else {
                    status.summary
                };
            }
        },
    );
}

/// `normalizeLanguageCode`, also for a POSIX locale such as `zh_TW.UTF-8`.
pub(super) fn language_code(value: &str) -> &'static str {
    let value = value
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .replace('_', "-");
    let find = |code: &str| {
        i18n::LANGUAGES
            .iter()
            .map(|(known, _)| *known)
            .find(|known| known.eq_ignore_ascii_case(code))
    };
    if let Some(code) = find(&value) {
        return code;
    }
    let base = value
        .split('-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if base == "zh" {
        let traditional = ["-tw", "-hk", "-mo", "-hant"]
            .iter()
            .any(|tag| value.to_ascii_lowercase().contains(tag));
        return if traditional { "zh-TW" } else { "zh-CN" };
    }
    find(&base).unwrap_or("en")
}

pub(super) fn set_language(s: &mut State, code: &str) {
    auto::cancel_countdown(s);
    i18n::set_language(code);
    let code = code.to_owned();
    s.backend.blocking(
        "app_config_set_values",
        move |host| {
            host.config_set_values(vec![ConfigWriteEntry {
                key: LANGUAGE_KEY.to_owned(),
                value: code,
            }])
        },
        |s, result, _tx| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

/// Opens the proxy dialog, which Settings can show too.
pub fn open_proxy_settings(s: &mut State) {
    auto::cancel_countdown(s);
    s.features.login.settings.proxy.open = true;
}

pub(super) fn save_proxy(s: &mut State, restart_after: bool) {
    let proxy = &mut s.features.login.settings.proxy;
    if proxy.saving || proxy.testing {
        return;
    }
    proxy.saving = true;
    let (server, enabled) = (proxy.server.text.trim().to_owned(), proxy.enabled);
    s.backend.blocking(
        "app_storage_set_proxy",
        move |host| {
            host.storage_set(PROXY_SERVER_KEY.to_owned(), server);
            host.storage_set(PROXY_ENABLED_KEY.to_owned(), enabled.to_string());
            host.storage_flush()
        },
        move |s, result, tx| {
            s.features.login.settings.proxy.saving = false;
            match result {
                Ok(()) if restart_after => restart(s, tx),
                Ok(()) => {
                    s.features.login.settings.proxy.open = false;
                    s.ui.toasts.success(i18n::display(
                        "prompt.proxy_settings.saved_restart_required",
                    ));
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

pub(super) fn test_proxy(s: &mut State) {
    let proxy = &mut s.features.login.settings.proxy;
    if proxy.saving || proxy.testing {
        return;
    }
    proxy.testing = true;
    let server = proxy.server.text.trim().to_owned();
    s.backend.call(
        "app_proxy_settings_test",
        move |_host| async move {
            vrcx_0_runtime_host_desktop::test_proxy_connectivity(&server, crate::VERSION).await
        },
        |s, result, _tx| {
            s.features.login.settings.proxy.testing = false;
            match result {
                Ok(result) => s.ui.toasts.success(i18n::display_with(
                    "prompt.proxy_settings.test_success",
                    &[("status", &result.status.to_string())],
                )),
                Err(error) => s.ui.toasts.error(i18n::display_with(
                    "prompt.proxy_settings.test_failed",
                    &[("message", &error)],
                )),
            }
        },
    );
}
