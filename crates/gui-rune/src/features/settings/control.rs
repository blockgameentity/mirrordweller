//! What control each manifest entry gets. Entries not listed here are drawn by
//! [`super::custom`].

/// A number typed by hand, stored as `shown * scale`.
#[derive(Debug, Clone, Copy)]
pub struct Number {
    pub key: &'static str,
    pub min: i64,
    pub max: i64,
    pub scale: i64,
    /// The key of its name, empty for a bare count.
    pub unit: &'static str,
}

const SECONDS: &str = "common.time_units.s";

#[derive(Debug, Clone, Copy)]
pub enum Control {
    /// A stored boolean; `inverted` when the label says the opposite of the key.
    Switch { key: &'static str, inverted: bool },
    /// A stored string out of `(value, label key)` pairs.
    Choice { key: &'static str, options: &'static [(&'static str, &'static str)] },
    Number(Number),
    /// A 0 to 100 percentage.
    Percent { key: &'static str },
    Custom,
}

const fn on(key: &'static str) -> Control {
    Control::Switch { key, inverted: false }
}

const fn off(key: &'static str) -> Control {
    Control::Switch { key, inverted: true }
}

const fn choice(key: &'static str, options: &'static [(&'static str, &'static str)]) -> Control {
    Control::Choice { key, options }
}

const fn number(key: &'static str, min: i64, max: i64, scale: i64, unit: &'static str) -> Control {
    Control::Number(Number { key, min, max, scale, unit })
}

#[must_use]
pub fn control(id: &str) -> Control {
    use super::options as o;
    match id {
        "system.startup.start-at-login" => on("StartAtWindowsStartup"),
        "system.startup.start-minimized" => on("VRCX_StartAsMinimizedState"),
        "system.window.close-to-tray" => on("VRCX_CloseToTray"),
        "system.window.background-mode" => on("backgroundModeEnabled"),
        "system.window.background-mode-delay" => on("backgroundModeDelayEnabled"),
        "system.window.background-mode-delay-minutes" => {
            number("backgroundModeDelayMinutes", 10, 600, 1, "view.background_image.rotation.minutes")
        }
        "system.vrchat.relaunch-after-crash" => on("relaunchVRChatAfterCrash"),
        "system.vrchat.quit-fix" => on("vrcQuitFix"),
        "system.vrchat.focus-on-join" => on("focusVrchatOnJoin"),
        "system.updates.auto-install" => on("autoInstallUpdatesOnStartup"),
        "system.updates.changelog-prompt" => on("showPostUpdateChangelogToast"),
        "system.network.auto-login-delay" => on("autoLoginDelayEnabled"),
        "system.network.auto-login-delay-seconds" => {
            number("autoLoginDelaySeconds", 0, 10, 1, SECONDS)
        }
        "interface.appearance.ctrl-wheel-zoom" => on("ctrlWheelZoom"),
        "interface.appearance.table-density" => choice("tableDensity", o::DENSITY),
        "interface.appearance.striped-tables" => on("dataTableStriped"),
        "interface.appearance.reduced-motion" => on("reducedMotionAndBlur"),
        "interface.appearance.accessible-status" => on("VRCX_accessibleStatusIndicators"),
        "interface.display.show-instance-id" => on("VRCX_showInstanceIdInLocation"),
        "interface.display.age-gated-instances" => on("VRCX_isAgeGatedInstancesVisible"),
        "interface.navigation.group-instance-cards" => on("sidebarShowGroupInstances"),
        "interface.navigation.hide-empty-group-instances" => on("sidebarHideEmptyGroupInstances"),
        "interface.navigation.new-dashboard-button" => on("showNewDashboardButton"),
        "interface.time-date.time-format" => choice("dtHour12", o::HOUR),
        "interface.time-date.iso-date" => on("dtIsoFormat"),
        "interface.time-date.week-start" => choice("weekStartsOn", o::WEEK),
        "interface.time-date.feed-time-display" => choice("feedTimeDisplayMode", o::FEED_TIME),
        "interface.user-colors.random-colors" => on("randomUserColours"),
        "interface.user-colors.random-color-style" => {
            choice("randomUserColourStyle", o::COLOUR_STYLE)
        }
        "interface.user-dialog.nicknames" => off("hideNicknames"),
        "interface.user-dialog.vrchat-notes" => off("hideUserNotes"),
        "interface.user-dialog.memos" => off("hideUserMemos"),
        "social.interaction.auto-decline-friend-requests" => on("autoDeclineFriendRequests"),
        "social.friend-log.hide-unfriends" => on("hideUnfriends"),
        "social.friend-bios.keep-up-to-date" => on("profileBioScanEnabled"),
        "social.hidden-feed.hide-all" => on("feedHiddenUsersHideAll"),
        "social.hidden-feed.hide-notifications" => on("feedHiddenUsersHideNotifications"),
        "social.hidden-feed.hide-private-location-changes" => on("hidePrivateFromFeed"),
        "notifications.in-app.layout" => choice("notificationLayout", o::LAYOUT),
        "notifications.in-app.icon-dot" => on("notificationIconDot"),
        "notifications.in-app.taskbar-dot" => on("taskbarIconDot"),
        "notifications.in-app.friend-log-dot" => on("friendLogNotificationDot"),
        "notifications.dnd.end-on-game-start" => on("notificationDoNotDisturbEndOnGameStart"),
        "notifications.dnd.busy-status" => on("busyStatusDoNotDisturb"),
        "notifications.dnd.hide-video-errors" => on("hideVideoErrorNotifications"),
        "notifications.desktop.when-to-display" => choice("desktopToast", o::DESKTOP_TOAST),
        "notifications.desktop.while-afk" => on("afkDesktopToast"),
        "notifications.desktop.sound" => on("desktopNotificationSound"),
        "notifications.desktop.friend-icons" => on("desktopNotificationAvatars"),
        "notifications.desktop_widget.opacity" => Control::Percent { key: "desktopWidgetOpacity" },
        "notifications.desktop_widget.order" => {
            choice("desktopWidgetNewestOnTop", o::WIDGET_ORDER)
        }
        "notifications.tts.when-to-play" => choice("notificationTTS", o::TTS),
        "notifications.tts.volume" => Control::Percent { key: "notificationTTSVolume" },
        "notifications.tts.name-mode" => choice("notificationTTSNameMode", o::TTS_NAME),
        "notifications.webhook.enabled" => on("webhookEnabled"),
        "notifications.webhook.pause-with-do-not-disturb" => on("webhookPauseWithDoNotDisturb"),
        "notifications.webhook.auth-events" => on("webhookAuthEventsEnabled"),
        "notifications.webhook.format" => choice("webhookFormat", o::WEBHOOK_FORMAT),
        "vr.notifications.when-to-display" => choice("overlayToast", o::OVERLAY_TOAST),
        "vr.notifications.xsoverlay" => on("xsNotifications"),
        "vr.notifications.ovrtoolkit-hud" => on("ovrtHudNotifications"),
        "vr.notifications.ovrtoolkit-wrist" => on("ovrtWristNotifications"),
        "vr.notifications.user-images" => on("imageNotifications"),
        "vr.notifications.timeout" => number("notificationTimeout", 0, 600, 1000, SECONDS),
        "vr.notifications.opacity" => Control::Percent { key: "notificationOpacity" },
        "vr.hmd.enabled" => on("hmdNotificationsEnabled"),
        "vr.hmd.start-mode" => choice("hmdNotificationStartMode", o::HMD_START),
        "vr.hmd.position" => choice("hmdNotificationPosition", o::HMD_POSITION),
        "vr.hmd.style" => choice("hmdNotificationStyle", o::HMD_STYLE),
        "vr.hmd.friend-icons" => on("hmdNotificationAvatars"),
        "vr.hmd.tracker-disconnect" => on("hmdNotificationTrackerDisconnect"),
        "vr.hmd.timeout" => number("hmdNotificationTimeout", 1, 30, 1000, SECONDS),
        "vr.hmd.opacity" => Control::Percent { key: "hmdNotificationOpacity" },
        "vr.wrist.enabled" => on("wristOverlayEnabled"),
        "vr.wrist.backend" => choice("wristOverlayBackend", o::WRIST_BACKEND),
        "vr.wrist.start-mode" => choice("wristOverlayStartMode", o::WRIST_START),
        "vr.wrist.button" => choice("wristOverlayButton", o::WRIST_BUTTON),
        "vr.wrist.hand" => choice("wristOverlayHand", o::WRIST_HAND),
        "vr.wrist.size" => choice("wristOverlaySize", o::WRIST_SIZE),
        "vr.wrist.dark-background" => on("wristOverlayDarkBackground"),
        "vr.wrist.hide-private-worlds" => on("wristOverlayHidePrivateWorlds"),
        "vr.wrist.device-status" => on("wristOverlayShowDevices"),
        "vr.wrist.battery-percent" => on("wristOverlayShowBatteryPercent"),
        "vr.wrist.show-seconds" => on("wristOverlayShowSeconds"),
        "media.screenshots.helper" => on("screenshotHelper"),
        "media.screenshots.modify-filename" => on("screenshotHelperModifyFilename"),
        "media.screenshots.copy-to-clipboard" => on("screenshotHelperCopyToClipboard"),
        "media.prints.save" => on("saveInstancePrints"),
        "media.prints.crop" => on("cropInstancePrints"),
        "media.prints.auto-delete" => on("autoDeleteOldPrints"),
        "media.prints.auto-delete-limit" => number("autoDeletePrintsLimit", 30, 60, 1, ""),
        "media.stickers.save" => on("saveInstanceStickers"),
        "media.emoji.save" => on("saveInstanceEmoji"),
        "integrations.discord.enabled" => on("discordActive"),
        "integrations.discord.world-integration" => on("discordWorldIntegration"),
        "integrations.discord.instance" => on("discordInstance"),
        "integrations.discord.show-platform" => on("discordShowPlatform"),
        "integrations.discord.show-private-details" => off("discordHideInvite"),
        "integrations.discord.join-button" => on("discordJoinButton"),
        "integrations.discord.show-images" => off("discordHideImage"),
        "integrations.discord.world-name-as-status" => on("discordWorldNameAsDiscordStatus"),
        "integrations.translation.enabled" => on("translationAPI"),
        "integrations.youtube.enabled" => on("youtubeAPI"),
        "advanced.storage.auto-sweep-cache" => on("autoSweepVRChatCache"),
        "advanced.storage.avatar-cleanup" => choice("avatarAutoCleanup", o::CLEANUP),
        "advanced.storage.gamelog" => off("gameLogDisabled"),
        "advanced.storage.feed-history" => off("feedPersistenceDisabled"),
        "advanced.troubleshooting.udon-exception-logging" => on("udonExceptionLogging"),
        "advanced.troubleshooting.resource-load-logging" => on("logResourceLoad"),
        _ => Control::Custom,
    }
}
