//! The settings manifest, ported 1:1 from
//! `src/shared/constants/settingsManifest.ts`: the ten tabs, every card and
//! every setting, with its label, description, dependency, restart flag,
//! preference key and platform gate.

/// `SETTINGS_TABS`: the tab id and its label key, in sidebar order.
pub static TABS: [(&str, &str); 10] = [
    ("system", "view.settings.category.system"),
    ("interface", "view.settings.category.interface"),
    ("social", "view.settings.category.social"),
    ("notifications", "view.settings.category.notifications"),
    ("vr", "view.settings.category.vr"),
    ("media", "view.settings.category.media"),
    ("ai", "view.settings.category.ai"),
    ("integrations", "view.settings.category.integrations"),
    ("advanced", "view.settings.category.advanced"),
    ("feedback", "view.settings.category.feedback"),
];

/// `SettingsCardDefinition`: one card inside a tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub id: &'static str,
    pub tab: &'static str,
    pub title_key: &'static str,
}

/// `SettingsManifestEntry`: one setting row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub id: &'static str,
    pub tab: &'static str,
    pub card_id: &'static str,
    pub label_key: &'static str,
    pub description_key: Option<&'static str>,
    pub depends_on: Option<&'static str>,
    pub requires_restart: bool,
    pub pref_key: Option<&'static str>,
    /// The platforms the row shows on; empty means every one.
    pub platforms: &'static [&'static str],
    pub requires: Option<&'static str>,
    /// `platformLabelKeys`: the label a platform swaps in.
    pub platform_label_keys: &'static [(&'static str, &'static str)],
}

impl Entry {
    /// `SETTINGS_DEFAULT_VALUES`: a boolean preference starts on unless the
    /// manifest marks it off, which is what `isSettingModified` compares with.
    #[must_use]
    pub fn default_on(&self) -> bool {
        self.pref_key.is_some()
    }
}

/// `SETTINGS_MANIFEST_CARDS`.
pub static CARDS: [Card; 45] = [
    Card { id: "system.startup", tab: "system", title_key: "view.settings.general.application.startup_header" },
    Card { id: "system.window", tab: "system", title_key: "view.settings.general.application.window_header" },
    Card { id: "system.vrchat", tab: "system", title_key: "view.settings.advanced.advanced_ui.behavior.header" },
    Card { id: "system.updates", tab: "system", title_key: "view.settings.general.application.updates_header" },
    Card { id: "system.network", tab: "system", title_key: "view.settings.general.application.network_header" },
    Card { id: "interface.appearance", tab: "interface", title_key: "view.settings.appearance.appearance.header" },
    Card { id: "interface.profile-appearance", tab: "interface", title_key: "view.settings.appearance.profile_appearance.header" },
    Card { id: "interface.display", tab: "interface", title_key: "view.settings.appearance.display.header" },
    Card { id: "interface.navigation", tab: "interface", title_key: "view.settings.interface.navigation.header" },
    Card { id: "interface.tables", tab: "interface", title_key: "view.settings.interface.lists_tables.header" },
    Card { id: "interface.time-date", tab: "interface", title_key: "view.settings.appearance.timedate.header" },
    Card { id: "interface.user-colors", tab: "interface", title_key: "view.settings.appearance.user_colors.header" },
    Card { id: "interface.user-dialog", tab: "interface", title_key: "view.settings.appearance.user_dialog.header" },
    Card { id: "social.interaction", tab: "social", title_key: "view.settings.social.interaction.header" },
    Card { id: "social.friend-log", tab: "social", title_key: "view.settings.appearance.friend_log.header" },
    Card { id: "social.friend-bios", tab: "social", title_key: "view.settings.social.friend_bios.header" },
    Card { id: "social.hidden-feed", tab: "social", title_key: "view.settings.social.hidden_feed.header" },
    Card { id: "social.favorites", tab: "social", title_key: "view.settings.social.favorites.header" },
    Card { id: "notifications.in-app", tab: "notifications", title_key: "view.settings.notifications.notifications.in_app.header" },
    Card { id: "notifications.dnd", tab: "notifications", title_key: "view.settings.notifications.notifications.do_not_disturb.header" },
    Card { id: "notifications.desktop", tab: "notifications", title_key: "view.settings.notifications.notifications.desktop_notifications.header" },
    Card { id: "notifications.desktop_widget", tab: "notifications", title_key: "view.settings.notifications.notifications.desktop_widget.header" },
    Card { id: "notifications.tts", tab: "notifications", title_key: "view.settings.notifications.notifications.text_to_speech.header" },
    Card { id: "notifications.webhook", tab: "notifications", title_key: "view.settings.notifications.notifications.webhook.header" },
    Card { id: "notifications.test", tab: "notifications", title_key: "view.settings.notifications.notifications.test_notification.header" },
    Card { id: "vr.notifications", tab: "vr", title_key: "view.settings.notifications.notifications.vr_notifications.header" },
    Card { id: "vr.hmd", tab: "vr", title_key: "view.settings.vr.hmd_notifications.header" },
    Card { id: "vr.wrist", tab: "vr", title_key: "view.settings.vr.wrist_overlay.header" },
    Card { id: "vr.test", tab: "vr", title_key: "view.settings.vr.test_mode.header" },
    Card { id: "media.screenshots", tab: "media", title_key: "view.settings.advanced.advanced.screenshot_helper.header" },
    Card { id: "media.prints", tab: "media", title_key: "view.settings.advanced.advanced.save_instance_prints_to_file.header" },
    Card { id: "media.stickers", tab: "media", title_key: "view.settings.advanced.advanced.save_instance_stickers_to_file.header" },
    Card { id: "media.emoji", tab: "media", title_key: "view.settings.advanced.advanced.save_instance_emoji_to_file.header" },
    Card { id: "ai.assistant", tab: "ai", title_key: "view.settings.ai.header" },
    Card { id: "ai.endpoints", tab: "ai", title_key: "view.tools.llm_endpoints.title" },
    Card { id: "ai.mcp", tab: "ai", title_key: "view.settings.integrations.mcp_server.header" },
    Card { id: "integrations.discord", tab: "integrations", title_key: "view.settings.discord_presence.discord_presence.header" },
    Card { id: "integrations.translation", tab: "integrations", title_key: "view.settings.advanced.advanced.translation_api.header" },
    Card { id: "integrations.youtube", tab: "integrations", title_key: "view.settings.advanced.advanced.youtube_api.header" },
    Card { id: "integrations.remote-database", tab: "integrations", title_key: "view.settings.advanced.advanced.remote_database.header" },
    Card { id: "integrations.api", tab: "integrations", title_key: "view.settings.integrations.integration_api.header" },
    Card { id: "advanced.storage", tab: "advanced", title_key: "view.settings.advanced.advanced_ui.storage.header" },
    Card { id: "advanced.troubleshooting", tab: "advanced", title_key: "view.settings.advanced.advanced_ui.troubleshooting.header" },
    Card { id: "advanced.import-recovery", tab: "advanced", title_key: "view.settings.advanced.advanced_ui.import_recovery.header" },
    Card { id: "advanced.usage-data", tab: "advanced", title_key: "view.settings.advanced.advanced_ui.usage_data.header" },
];

/// `SETTINGS_MANIFEST`: every setting, in card then declaration order.
#[path = "settingsentries.rs"]
mod entries;
pub use entries::*;

/// `SettingsAvailabilityContext`: what the host can do, for the gates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    pub platform: &'static str,
    pub game_log_ingest: bool,
    pub update_check_disabled_build: bool,
}

#[path = "settingsmanifest_part.rs"]
mod part;
pub use part::*;
