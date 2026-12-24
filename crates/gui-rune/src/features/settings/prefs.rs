//! The stored preferences, read and written exactly as the web build did.
//!
//! Two stores: the profile config table (keys `config:vrcx_<name>`, strings,
//! booleans as `"true"`/`"false"`) and the small host storage file for the few
//! things read before the database opens.

use std::collections::HashMap;

/// Kept in host storage under their own names, not in the config table.
const STORAGE_KEYS: &[&str] = &[
    "VRCX_StartAsMinimizedState",
    "VRCX_CloseToTray",
    "VRCX_SystemWindowFrame",
    "VRCX_ProxyEnabled",
    "VRCX_ProxyServer",
    super::RENDERER_KEY,
];

/// `configRepository`'s key: the `VRCX_` prefix stripped and lowercased.
#[must_use]
pub fn config_key(name: &str) -> String {
    let name = name.trim();
    if let Some(rest) = name.strip_prefix("config:") {
        return format!("config:{}", rest.to_lowercase());
    }
    let stripped = name.strip_prefix("VRCX_").unwrap_or(name);
    format!("config:vrcx_{}", stripped.to_lowercase())
}

#[must_use]
pub fn in_storage(name: &str) -> bool {
    STORAGE_KEYS.contains(&name)
}

/// What a key means while nothing is stored under it.
#[must_use]
pub fn default_of(name: &str) -> &'static str {
    match name {
        "rightSidebarOpen" | "showNewDashboardButton" | "screenshotHelper"
        | "VRCX_isAgeGatedInstancesVisible" | "sidebarShowGroupInstances"
        | "sidebarHideEmptyGroupInstances" | "showUserDialogProfileBackground"
        | "showUserDialogAvatarFrame" | "showUserDialogProfileEffect"
        | "showUserDialogNameplateEffect" | "showSidebarAvatarFrame" | "showSidebarNameplate"
        | "showHoverCardAvatarFrame" | "showFriendsLocationsPeopleAvatarFrame"
        | "showFriendsLocationsWorldsAvatarFrame" | "showFriendsLocationsWorldsNameplate"
        | "showActivityJourneyAvatarFrame" | "showActivityJourneyNameplate"
        | "friendLogNotificationDot" | "notificationIconDot" | "taskbarIconDot"
        | "showPostUpdateChangelogToast" | "autoInstallUpdatesOnStartup"
        | "desktopNotificationAvatars" | "busyStatusDoNotDisturb" | "imageNotifications"
        | "hmdNotificationAvatars" | "hmdNotificationTrackerDisconnect"
        | "desktopWidgetNewestOnTop" | "webhookAuthEventsEnabled" | "wristOverlayDarkBackground"
        | "wristOverlayShowDevices" | "vrcQuitFix" | "anonymousUsageTelemetry"
        | "feedHiddenUsersHideNotifications" | "discordInstance" | "discordHideInvite"
        | "notificationDoNotDisturbEndOnGameStart"
        | "discordShowPlatform" | "discordWorldIntegration" => "true",
        "recentActionCooldownMinutes" | "autoDeletePrintsLimit" | "backgroundModeDelayMinutes" => "60",
        "weekStartsOn" => "1",
        "autoLoginDelaySeconds" => "0",
        "notificationTTSVolume" | "notificationOpacity" => "100",
        "notificationTimeout" => "3000",
        "hmdNotificationTimeout" => "5000",
        "hmdNotificationOpacity" => "90",
        "desktopWidgetOpacity" => "55",
        "VRCX_tablePageSize" => "20",
        "maxTableSize_v2" => "500",
        "searchLimit" => "50000",
        "notificationLayout" => "notification-center",
        "tableDensity" => "standard",
        "randomUserColourStyle" => "classic",
        "desktopToast" | "notificationTTS" => "Never",
        "overlayToast" => "Game Running",
        "hmdNotificationStartMode" | "wristOverlayStartMode" => "vrchatVrMode",
        "hmdNotificationPosition" => "bottom",
        "hmdNotificationStyle" => "standard",
        "webhookFormat" => "generic",
        "wristOverlayBackend" => "auto",
        "wristOverlayButton" => "grip",
        "wristOverlayHand" => "left",
        "wristOverlaySize" => "normal",
        "avatarAutoCleanup" => "Off",
        "feedTimeDisplayMode" => "relative",
        "bioLanguage" | "appLanguage" => "en",
        "translationAPIType" => "google",
        "notificationTTSNameMode" => "username",
        "VRCX_fontFamily" => "geist",
        "VRCX_cjkFontPack" => "noto",
        "ThemeMode" => "system",
        "VRCX_themeColor" => "default",
        "VRCX_ZoomLevel" => "100",
        "feedHiddenUsers" | "localFavoriteFriendsGroups" => "[]",
        "webhookUrl" | "notificationTTSVoiceNative"
        | "userGeneratedContentPath" | "translationEndpointId" | "translationAPIModel"
        | "translationAPIPrompt" | "translationAPIReasoningEffort" | "translationAPIKey"
        | "youtubeAPIKey" | "customFontFamily" | "customFontPrimary" | "customFontSecondary"
        | "customFontOverride" | "VRCX_ProxyServer" | "VRCX_ProxyEnabled" => "",
        _ => "false",
    }
}

/// Every preference as stored.
#[derive(Debug, Clone, Default)]
pub struct Prefs {
    /// By [`config_key`].
    pub config: HashMap<String, String>,
    /// By storage key.
    pub storage: HashMap<String, String>,
}

impl Prefs {
    /// The stored string, or `None` while nothing usable is stored.
    #[must_use]
    pub fn raw(&self, name: &str) -> Option<&str> {
        let value = if in_storage(name) {
            self.storage.get(name)
        } else {
            self.config.get(&config_key(name))
        };
        value.map(String::as_str).filter(|value| *value != "undefined")
    }

    #[must_use]
    pub fn str(&self, name: &str) -> String {
        if name == "notificationTTSNameMode" {
            return self.tts_name_mode().to_owned();
        }
        self.raw(name).unwrap_or_else(|| default_of(name)).to_owned()
    }

    #[must_use]
    pub fn bool(&self, name: &str) -> bool {
        if name == "VRCX_ProxyEnabled" {
            return self.proxy_enabled();
        }
        self.raw(name).unwrap_or_else(|| default_of(name)) == "true"
    }

    #[must_use]
    pub fn int(&self, name: &str) -> i64 {
        let fallback = || default_of(name).parse().unwrap_or(0);
        self.raw(name)
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or_else(fallback)
    }

    /// Older profiles had a switch for speaking nicknames instead of a mode.
    fn tts_name_mode(&self) -> &str {
        match self.raw("notificationTTSNameMode") {
            Some(mode @ ("username" | "note" | "usernameAndNote")) => mode,
            _ if self.bool("notificationTTSNickName") => "note",
            _ => "username",
        }
    }

    /// A stored JSON array of strings; hidden users may also be objects.
    #[must_use]
    pub fn list(&self, name: &str) -> Vec<String> {
        let parsed: Vec<serde_json::Value> =
            serde_json::from_str(&self.str(name)).unwrap_or_default();
        let mut out: Vec<String> = Vec::new();
        for item in &parsed {
            let text = item
                .as_str()
                .or_else(|| item.get("userId").and_then(serde_json::Value::as_str))
                .map(str::trim)
                .unwrap_or_default();
            if !text.is_empty() && !out.iter().any(|seen| seen == text) {
                out.push(text.to_owned());
            }
        }
        out
    }

    /// An unset switch is on when a server is configured, as older builds had
    /// no switch at all.
    #[must_use]
    fn proxy_enabled(&self) -> bool {
        let stored = self.raw("VRCX_ProxyEnabled").unwrap_or_default().trim().to_lowercase();
        if stored.is_empty() {
            return !self.str("VRCX_ProxyServer").trim().is_empty();
        }
        matches!(stored.as_str(), "true" | "1" | "yes" | "on")
    }

    /// Records `value` locally and returns what was there.
    pub fn put(&mut self, name: &str, value: String) -> Option<String> {
        if in_storage(name) {
            self.storage.insert(name.to_owned(), value)
        } else {
            self.config.insert(config_key(name), value)
        }
    }

    /// Puts back what [`Prefs::put`] replaced.
    pub fn restore(&mut self, name: &str, previous: Option<String>) {
        let (map, key) = if in_storage(name) {
            (&mut self.storage, name.to_owned())
        } else {
            (&mut self.config, config_key(name))
        };
        match previous {
            Some(value) => map.insert(key, value),
            None => map.remove(&key),
        };
    }
}
