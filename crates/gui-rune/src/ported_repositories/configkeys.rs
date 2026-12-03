//! `ConfigKeys`, ported 1:1 from `src/repositories/configKeys.ts`.
//!
//! The table is the app's typed configuration schema: every key's declared
//! type and the value a fresh install starts with. `null` is a key with no
//! default at all, which `ConfigValue::Empty` carries.

/// `ConfigValueType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigValueType {
    Text,
    Int,
    Float,
    Bool,
}

/// `ConfigDefaultValue`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConfigValue {
    Text(&'static str),
    Int(i64),
    Float(f64),
    Bool(bool),
    /// A JSON document, which the source holds as a stringified object.
    Json(&'static str),
    /// `null`: no default.
    Empty,
}

use ConfigValue::{Bool, Empty, Int, Text};

/// One entry: the key, its type and its default.
pub type ConfigKey = (&'static str, ConfigValueType, ConfigValue);

/// `ConfigKeys`, in the source's declaration order.
pub const CONFIG_KEYS: &[ConfigKey] = &[
    ("databaseVersion", ConfigValueType::Int, Int(0)),
    ("appLanguage", ConfigValueType::Text, Empty),
    ("maxTableSize_v2", ConfigValueType::Int, Int(500)),
    ("searchLimit", ConfigValueType::Int, Int(50000)),
    ("autoInstallUpdatesOnStartup", ConfigValueType::Bool, Bool(true)),
    ("id", ConfigValueType::Text, Text("")),
    ("branch", ConfigValueType::Text, Text("")),
    ("telemetryInstallId", ConfigValueType::Text, Empty),
    ("telemetryBasicInfoReportedVersion", ConfigValueType::Text, Text("")),
    ("telemetryConfigReportedVersion", ConfigValueType::Text, Text("")),
    ("lastUserLoggedIn", ConfigValueType::Text, Empty),
    ("isFriendsGroupFavorites", ConfigValueType::Bool, Bool(true)),
    ("isFriendsGroupOnline", ConfigValueType::Bool, Bool(true)),
    ("isFriendsGroupActive", ConfigValueType::Bool, Bool(false)),
    ("isFriendsGroupOffline", ConfigValueType::Bool, Bool(true)),
    ("sidebarGroupByInstance", ConfigValueType::Bool, Bool(true)),
    ("sidebarGroupByInstanceCollapsed", ConfigValueType::Bool, Bool(false)),
    ("sidebarFavoriteGroups", ConfigValueType::Text, Empty),
    ("isHideFriendsInSameInstance", ConfigValueType::Bool, Bool(true)),
    ("isSameInstanceAboveFavorites", ConfigValueType::Bool, Bool(false)),
    ("isSidebarDivideByFriendGroup", ConfigValueType::Bool, Bool(false)),
    ("sidebarCompactRows", ConfigValueType::Bool, Bool(false)),
    ("sidebarShowGroupInstances", ConfigValueType::Bool, Bool(true)),
    ("sidebarHideEmptyGroupInstances", ConfigValueType::Bool, Bool(true)),
    ("rightSidebarOpen", ConfigValueType::Bool, Bool(true)),
    ("sidebarSortMethod1", ConfigValueType::Text, Text("Sort by Status")),
    ("sidebarSortMethod2", ConfigValueType::Text, Text("Sort Alphabetically")),
    ("sidebarSortMethod3", ConfigValueType::Text, Text("")),
    ("sidebarFavoriteGroupOrder", ConfigValueType::Text, Empty),
    ("sidebarTabLayout", ConfigValueType::Text, Empty),
    ("navIsCollapsed", ConfigValueType::Bool, Bool(false)),
    ("StartAtWindowsStartup", ConfigValueType::Bool, Bool(false)),
    ("CloseToTray", ConfigValueType::Bool, Bool(false)),
    ("autoLoginDelayEnabled", ConfigValueType::Bool, Bool(false)),
    ("autoLoginDelaySeconds", ConfigValueType::Int, Int(0)),
    ("backgroundModeDelayEnabled", ConfigValueType::Bool, Bool(false)),
    ("backgroundModeDelayMinutes", ConfigValueType::Int, Int(60)),
    ("weekStartsOn", ConfigValueType::Int, Int(1)),
    ("ThemeMode", ConfigValueType::Text, Empty),
    ("themeColor", ConfigValueType::Text, Text("default")),
    ("lastDarkTheme", ConfigValueType::Text, Empty),
    ("ZoomLevel", ConfigValueType::Int, Int(100)),
    ("fontFamily", ConfigValueType::Text, Text("geist")),
    ("customFontFamily", ConfigValueType::Text, Text("")),
    ("customFontPrimary", ConfigValueType::Text, Text("")),
    ("customFontSecondary", ConfigValueType::Text, Text("")),
    ("customFontOverride", ConfigValueType::Text, Text("")),
    ("cjkFontPack", ConfigValueType::Text, Text("noto")),
    ("dtHour12", ConfigValueType::Bool, Bool(false)),
    ("dtIsoFormat", ConfigValueType::Bool, Bool(false)),
    ("hideNicknames", ConfigValueType::Bool, Bool(false)),
    ("showInstanceIdInLocation", ConfigValueType::Bool, Bool(false)),
    ("isAgeGatedInstancesVisible", ConfigValueType::Bool, Bool(true)),
    ("showUserDialogProfileBackground", ConfigValueType::Bool, Bool(true)),
    ("showUserDialogAvatarFrame", ConfigValueType::Bool, Bool(true)),
    ("showUserDialogProfileEffect", ConfigValueType::Bool, Bool(true)),
    ("showUserDialogNameplateEffect", ConfigValueType::Bool, Bool(true)),
    ("showSidebarAvatarFrame", ConfigValueType::Bool, Bool(true)),
    ("showSidebarNameplate", ConfigValueType::Bool, Bool(true)),
    ("showHoverCardAvatarFrame", ConfigValueType::Bool, Bool(true)),
    ("showHoverCardProfileEffect", ConfigValueType::Bool, Bool(false)),
    ("showHoverCardNameplate", ConfigValueType::Bool, Bool(false)),
    ("showFriendsLocationsPeopleAvatarFrame", ConfigValueType::Bool, Bool(true)),
    ("showFriendsLocationsPeopleNameplate", ConfigValueType::Bool, Bool(false)),
    ("showFriendsLocationsWorldsAvatarFrame", ConfigValueType::Bool, Bool(true)),
    ("showFriendsLocationsWorldsNameplate", ConfigValueType::Bool, Bool(true)),
    ("showActivityJourneyAvatarFrame", ConfigValueType::Bool, Bool(true)),
    ("showActivityJourneyNameplate", ConfigValueType::Bool, Bool(true)),
    ("hideUserMemos", ConfigValueType::Bool, Bool(false)),
    ("hideUserNotes", ConfigValueType::Bool, Bool(false)),
    ("compactTableMode", ConfigValueType::Bool, Bool(false)),
    ("dataTableStriped", ConfigValueType::Bool, Bool(false)),
    ("tableDensity", ConfigValueType::Text, Text("standard")),
    ("reducedMotionAndBlur", ConfigValueType::Bool, Bool(false)),
    ("ctrlWheelZoom", ConfigValueType::Bool, Bool(false)),
    ("tablePageSize", ConfigValueType::Int, Int(20)),
    ("randomUserColours", ConfigValueType::Bool, Bool(false)),
    ("randomUserColourStyle", ConfigValueType::Text, Text("classic")),
    ("backgroundImageEnabled", ConfigValueType::Bool, Bool(false)),
    ("backgroundImageMode", ConfigValueType::Text, Text("off")),
    ("backgroundImageProviderId", ConfigValueType::Text, Text("nasa-epic")),
    ("backgroundImageDecorationUrl", ConfigValueType::Text, Text("")),
    ("backgroundImageScrim", ConfigValueType::Text, Text("balanced")),
    ("officialBackgroundEnabled", ConfigValueType::Bool, Bool(false)),
    ("officialBackgroundProviderId", ConfigValueType::Text, Text("nasa-epic")),
    ("communityThemeEnabled", ConfigValueType::Bool, Bool(false)),
    ("communityThemeId", ConfigValueType::Text, Text("")),
    ("communityThemeVersion", ConfigValueType::Text, Text("")),
    ("communityThemeCssSnapshot", ConfigValueType::Text, Text("")),
    ("communityThemeOverrideCss", ConfigValueType::Text, Text("")),
    ("communityThemeOverrideEnabled", ConfigValueType::Bool, Bool(true)),
    ("communityThemeInstalledThemes", ConfigValueType::Text, Text("[]")),
    ("themeMarketplaceCatalogUrl", ConfigValueType::Text, Text("")),
    ("bioLanguage", ConfigValueType::Text, Text("en")),
    ("relaunchVRChatAfterCrash", ConfigValueType::Bool, Bool(false)),
    ("vrcQuitFix", ConfigValueType::Bool, Bool(true)),
    ("focusVrchatOnJoin", ConfigValueType::Bool, Bool(false)),
    ("autoSweepVRChatCache", ConfigValueType::Bool, Bool(false)),
    ("saveInstancePrints", ConfigValueType::Bool, Bool(false)),
    ("cropInstancePrints", ConfigValueType::Bool, Bool(false)),
    ("autoDeleteOldPrints", ConfigValueType::Bool, Bool(false)),
    ("autoDeletePrintsLimit", ConfigValueType::Int, Int(60)),
    ("autoDeletePrintsFavoriteIds", ConfigValueType::Text, Text("[]")),
    ("saveInstanceStickers", ConfigValueType::Bool, Bool(false)),
    ("saveInstanceEmoji", ConfigValueType::Bool, Bool(false)),
    ("avatarRemoteDatabase", ConfigValueType::Bool, Bool(true)),
    ("screenshotHelper", ConfigValueType::Bool, Bool(true)),
    ("screenshotHelperModifyFilename", ConfigValueType::Bool, Bool(false)),
    ("screenshotHelperCopyToClipboard", ConfigValueType::Bool, Bool(false)),
    ("gameLogDisabled", ConfigValueType::Bool, Bool(false)),
    ("feedPersistenceDisabled", ConfigValueType::Bool, Bool(false)),
    ("avatarAutoCleanup", ConfigValueType::Text, Text("Off")),
    ("anonymousUsageTelemetry", ConfigValueType::Bool, Bool(true)),
    ("userGeneratedContentPath", ConfigValueType::Text, Text("")),
    ("logResourceLoad", ConfigValueType::Bool, Bool(false)),
    ("udonExceptionLogging", ConfigValueType::Bool, Bool(false)),
    ("showNewDashboardButton", ConfigValueType::Bool, Bool(true)),
    ("backgroundModeEnabled", ConfigValueType::Bool, Bool(false)),
    ("youtubeAPI", ConfigValueType::Bool, Bool(false)),
    ("youtubeAPIKey", ConfigValueType::Text, Text("")),
    ("translationAPI", ConfigValueType::Bool, Bool(false)),
    ("translationAPIKey", ConfigValueType::Text, Text("")),
    ("translationAPIType", ConfigValueType::Text, Text("google")),
    ("translationEndpointId", ConfigValueType::Text, Text("")),
    ("chatboxTranslateTarget", ConfigValueType::Text, Text("en")),
    ("chatboxTranslateEnabled", ConfigValueType::Bool, Bool(false)),
    ("translationAPIModel", ConfigValueType::Text, Text("")),
    ("translationAPIPrompt", ConfigValueType::Text, Text("")),
    ("translationAPIReasoningEffort", ConfigValueType::Text, Text("")),
    ("desktopToast", ConfigValueType::Text, Text("Never")),
    ("afkDesktopToast", ConfigValueType::Bool, Bool(false)),
    ("overlayToast", ConfigValueType::Text, Text("Game Running")),
    ("desktopNotificationSound", ConfigValueType::Bool, Bool(false)),
    ("desktopNotificationAvatars", ConfigValueType::Bool, Bool(true)),
    ("notificationDoNotDisturbEndOnGameStart", ConfigValueType::Bool, Bool(true)),
    ("busyStatusDoNotDisturb", ConfigValueType::Bool, Bool(true)),
    ("hideVideoErrorNotifications", ConfigValueType::Bool, Bool(false)),
    ("notificationLayout", ConfigValueType::Text, Text("notification-center")),
    ("notificationTTS", ConfigValueType::Text, Text("Never")),
    ("notificationTTSVoiceNative", ConfigValueType::Text, Text("")),
    ("notificationTTSVolume", ConfigValueType::Int, Int(100)),
    ("notificationTTSNameMode", ConfigValueType::Text, Text("username")),
    ("notificationTTSNickName", ConfigValueType::Bool, Bool(false)),
    ("notificationIconDot", ConfigValueType::Bool, Bool(true)),
    ("taskbarIconDot", ConfigValueType::Bool, Bool(true)),
    ("showPostUpdateChangelogToast", ConfigValueType::Bool, Bool(true)),
    ("xsNotifications", ConfigValueType::Bool, Bool(false)),
    ("ovrtHudNotifications", ConfigValueType::Bool, Bool(false)),
    ("ovrtWristNotifications", ConfigValueType::Bool, Bool(false)),
    ("imageNotifications", ConfigValueType::Bool, Bool(true)),
    ("notificationTimeout", ConfigValueType::Int, Int(3000)),
    ("notificationOpacity", ConfigValueType::Int, Int(100)),
    ("hmdNotificationsEnabled", ConfigValueType::Bool, Bool(false)),
    ("hmdNotificationStartMode", ConfigValueType::Text, Text("vrchatVrMode")),
    ("hmdNotificationTimeout", ConfigValueType::Int, Int(5000)),
    ("hmdNotificationOpacity", ConfigValueType::Int, Int(90)),
    ("hmdNotificationPosition", ConfigValueType::Text, Text("bottom")),
    ("hmdNotificationStyle", ConfigValueType::Text, Text("standard")),
    ("hmdNotificationAvatars", ConfigValueType::Bool, Bool(true)),
    ("hmdNotificationTrackerDisconnect", ConfigValueType::Bool, Bool(true)),
    ("desktopWidgetOpacity", ConfigValueType::Int, Int(55)),
    ("desktopWidgetNewestOnTop", ConfigValueType::Bool, Bool(true)),
    ("webhookEnabled", ConfigValueType::Bool, Bool(false)),
    ("webhookAuthEventsEnabled", ConfigValueType::Bool, Bool(true)),
    ("webhookPauseWithDoNotDisturb", ConfigValueType::Bool, Bool(false)),
    ("webhookUrl", ConfigValueType::Text, Text("")),
    ("webhookFormat", ConfigValueType::Text, Text("generic")),
    ("wristOverlayEnabled", ConfigValueType::Bool, Bool(false)),
    ("wristOverlayStartMode", ConfigValueType::Text, Text("vrchatVrMode")),
    ("wristOverlayButton", ConfigValueType::Text, Text("grip")),
    ("wristOverlayHand", ConfigValueType::Text, Text("left")),
    ("wristOverlaySize", ConfigValueType::Text, Text("normal")),
    ("wristOverlayHidePrivateWorlds", ConfigValueType::Bool, Bool(false)),
    ("wristOverlayDarkBackground", ConfigValueType::Bool, Bool(true)),
    ("wristOverlayShowDevices", ConfigValueType::Bool, Bool(true)),
    ("wristOverlayShowBatteryPercent", ConfigValueType::Bool, Bool(false)),
    ("wristOverlayShowSeconds", ConfigValueType::Bool, Bool(false)),
    ("autoAcceptInviteRequests", ConfigValueType::Text, Text("Off")),
    ("autoDeclineFriendRequests", ConfigValueType::Bool, Bool(false)),
    ("autoAcceptInviteGroups", ConfigValueType::Text, Text("[]")),
    ("autoAcceptInviteStatuses", ConfigValueType::Text, Text("[]")),
    ("autoAcceptInviteMessageSlot", ConfigValueType::Text, Text("")),
    ("presenceAutomationTimeRules", ConfigValueType::Text, Text("[]")),
    ("presenceAutomationContextRules", ConfigValueType::Text, Text("[]")),
    ("presenceAutomationStableLocationMs", ConfigValueType::Int, Int(30000)),
    ("vrcRegistryAutoBackup", ConfigValueType::Bool, Bool(true)),
    ("vrcRegistryAskRestore", ConfigValueType::Bool, Bool(true)),
    ("VRChatRegistryBackups", ConfigValueType::Text, Empty),
    ("VRChatRegistryLastBackupDate", ConfigValueType::Text, Empty),
    ("VRChatRegistryLastRestoreCheck", ConfigValueType::Text, Empty),
    ("feedTableFilters", ConfigValueType::Text, Text("[]")),
    ("feedViewMode", ConfigValueType::Text, Text("table")),
    ("feedColumnsConfig", ConfigValueType::Text, Text("[]")),
    ("feedTimeDisplayMode", ConfigValueType::Text, Text("relative")),
    ("hidePrivateFromFeed", ConfigValueType::Bool, Bool(false)),
    ("friendLogNotificationDot", ConfigValueType::Bool, Bool(true)),
    ("hideUnfriends", ConfigValueType::Bool, Bool(false)),
    ("profileBioScanEnabled", ConfigValueType::Bool, Bool(false)),
    ("recentActionCooldownEnabled", ConfigValueType::Bool, Bool(false)),
    ("recentActionCooldownMinutes", ConfigValueType::Int, Int(60)),
    ("FavoritesFriendSort", ConfigValueType::Text, Text("date")),
    ("FavoritesWorldSort", ConfigValueType::Text, Text("date")),
    ("FavoritesAvatarSort", ConfigValueType::Text, Text("date")),
    ("notificationTableFilters", ConfigValueType::Text, Text("[]")),
    ("playerModerationTableFilters", ConfigValueType::Text, Text("[]")),
    ("friendLogTableFilters", ConfigValueType::Text, Text("[]")),
    ("gameLogTableFilters", ConfigValueType::Text, Text("[]")),
    ("gameLogTableVIPFilter", ConfigValueType::Bool, Bool(false)),
    ("gameLogSessionsFilters", ConfigValueType::Text, Text("[]")),
    ("gameLogSessionsVIPFilter", ConfigValueType::Bool, Bool(false)),
    ("gameLogSessionsDateFrom", ConfigValueType::Text, Text("")),
    ("gameLogSessionsDateTo", ConfigValueType::Text, Text("")),
    ("gameLogViewMode", ConfigValueType::Text, Empty),
    ("MyAvatarsViewMode", ConfigValueType::Text, Text("grid")),
    ("UserDialogAvatarSort", ConfigValueType::Text, Text("name")),
    ("FriendLocationShowFavoritesInOnline", ConfigValueType::Bool, Bool(false)),
    ("FriendLocationShowSameInstance", ConfigValueType::Bool, Bool(false)),
    ("FriendLocationViewMode", ConfigValueType::Text, Text("people")),
    ("groupCalendarShowFeaturedEvents", ConfigValueType::Bool, Bool(false)),
    ("toolsRecentList", ConfigValueType::Text, Text("[]")),
    ("boopRecentEmojis", ConfigValueType::Text, Text("[]")),
    ("screenshotGalleryFolder", ConfigValueType::Text, Text("")),
    ("activityPageMode", ConfigValueType::Text, Empty),
    ("activityPageRange", ConfigValueType::Text, Empty),
    ("activityPageShowHomeWorld", ConfigValueType::Bool, Bool(false)),
    ("activityPageCompanionOrder", ConfigValueType::Text, Empty),
    ("activityFriendPeriodDays", ConfigValueType::Text, Empty),
    ("overlapExcludeEnabled", ConfigValueType::Bool, Bool(false)),
    ("overlapExcludeStart", ConfigValueType::Text, Text("1")),
    ("overlapExcludeEnd", ConfigValueType::Text, Text("6")),
    ("statusBarVisibility", ConfigValueType::Text, Empty),
    ("statusBarClocks", ConfigValueType::Text, Empty),
    ("statusBarClockCount", ConfigValueType::Text, Empty),
    ("lastGameOfflineAt", ConfigValueType::Text, Empty),
    ("lastGameSessionMs", ConfigValueType::Text, Empty),
    ("localFavoriteFriendsGroups", ConfigValueType::Text, Empty),
    ("feedHiddenUsers", ConfigValueType::Text, Empty),
    ("feedHiddenUsersHideNotifications", ConfigValueType::Bool, Bool(true)),
    ("feedHiddenUsersHideAll", ConfigValueType::Bool, Bool(false)),
    ("onboarding_welcome_seen", ConfigValueType::Bool, Bool(false)),
    ("worldCollectionShareCoachmarkSeen", ConfigValueType::Bool, Bool(false)),
    ("avatarRemoteDatabaseProvider", ConfigValueType::Text, Text("")),
];

/// The definition for a key, or `None` when the schema does not declare it.
#[must_use]
pub fn definition(key: &str) -> Option<&'static ConfigKey> {
    CONFIG_KEYS.iter().find(|(candidate, _, _)| *candidate == key)
}

/// Whether the schema declares a key.
#[must_use]
pub fn has_key(key: &str) -> bool {
    definition(key).is_some()
}

/// The declared type of a key.
#[must_use]
pub fn value_type(key: &str) -> Option<ConfigValueType> {
    definition(key).map(|(_, kind, _)| *kind)
}

/// The default of a key, or `None` when it is undeclared or has no default.
#[must_use]
pub fn default_value(key: &str) -> Option<ConfigValue> {
    match definition(key).map(|(_, _, value)| *value) {
        Some(ConfigValue::Empty) | None => None,
        Some(value) => Some(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schema_declares_every_key_once() {
        let mut keys: Vec<&str> = CONFIG_KEYS.iter().map(|(key, _, _)| *key).collect();
        let total = keys.len();
        assert!(total > 200, "{total}");
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), total, "a key is declared twice");
    }

    #[test]
    fn a_lookup_follows_the_declared_type_and_default() {
        assert_eq!(value_type("databaseVersion"), Some(ConfigValueType::Int));
        assert_eq!(default_value("databaseVersion"), Some(ConfigValue::Int(0)));
        assert_eq!(value_type("maxTableSize_v2"), Some(ConfigValueType::Int));
        assert_eq!(default_value("isFriendsGroupOnline"), Some(ConfigValue::Bool(true)));
        assert_eq!(default_value("isFriendsGroupActive"), Some(ConfigValue::Bool(false)));
        assert_eq!(default_value("savedCredentials"), Some(ConfigValue::Text("{}")));
        // A declared key with no default.
        assert_eq!(value_type("appLanguage"), Some(ConfigValueType::Text));
        assert_eq!(default_value("appLanguage"), None);
    }

    #[test]
    fn an_undeclared_key_is_absent_rather_than_defaulted() {
        assert!(!has_key(""));
        assert!(!has_key("noSuchSetting"));
        assert_eq!(definition("noSuchSetting"), None);
        assert_eq!(value_type("noSuchSetting"), None);
        assert_eq!(default_value("noSuchSetting"), None);
    }
}

