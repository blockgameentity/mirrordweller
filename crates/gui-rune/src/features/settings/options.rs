//! The fixed choices, as `(stored value, label key)`.

pub type Options = &'static [(&'static str, &'static str)];

pub const DENSITY: Options = &[
    ("standard", "view.settings.appearance.appearance.table_density_standard"),
    ("compact", "view.settings.appearance.appearance.table_density_compact"),
];
pub const HOUR: Options = &[
    ("true", "view.settings.appearance.timedate.time_format_12"),
    ("false", "view.settings.appearance.timedate.time_format_24"),
];
pub const WEEK: Options = &[
    ("1", "common.days.monday"),
    ("0", "common.days.sunday"),
    ("6", "common.days.saturday"),
];
pub const FEED_TIME: Options = &[
    ("relative", "view.settings.appearance.timedate.feed_time_display_relative"),
    ("exact", "view.settings.appearance.timedate.feed_time_display_exact"),
];
pub const COLOUR_STYLE: Options = &[
    ("classic", "view.settings.appearance.user_colors.random_color_styles.classic"),
    ("pastel", "view.settings.appearance.user_colors.random_color_styles.pastel"),
    ("warm", "view.settings.appearance.user_colors.random_color_styles.warm"),
    ("cool", "view.settings.appearance.user_colors.random_color_styles.cool"),
];
pub const LAYOUT: Options = &[
    ("notification-center", "view.settings.notifications.notifications.layout_notification_center"),
    ("table", "view.settings.notifications.notifications.layout_table"),
];
pub const WIDGET_ORDER: Options = &[
    ("true", "view.settings.notifications.notifications.desktop_widget.order_newest_top"),
    ("false", "view.settings.notifications.notifications.desktop_widget.order_newest_bottom"),
];
pub const DESKTOP_TOAST: Options = &[
    ("Never", "view.settings.notifications.notifications.conditions.never"),
    ("Desktop Mode", "view.settings.notifications.notifications.conditions.desktop"),
    ("Inside VR", "view.settings.notifications.notifications.conditions.inside_vr"),
    ("Outside VR", "view.settings.notifications.notifications.conditions.outside_vr"),
    ("Game Running", "view.settings.notifications.notifications.conditions.inside_vrchat"),
    ("Game Closed", "view.settings.notifications.notifications.conditions.outside_vrchat"),
    ("Always", "view.settings.notifications.notifications.conditions.always"),
];
pub const OVERLAY_TOAST: Options = &[
    ("Never", "view.settings.notifications.notifications.conditions.never"),
    ("Game Running", "view.settings.notifications.notifications.conditions.inside_vrchat"),
    ("Game Closed", "view.settings.notifications.notifications.conditions.outside_vrchat"),
    ("Always", "view.settings.notifications.notifications.conditions.always"),
];
pub const TTS: Options = &[
    ("Never", "view.settings.notifications.notifications.conditions.never"),
    ("Inside VR", "view.settings.notifications.notifications.conditions.inside_vr"),
    ("Game Running", "view.settings.notifications.notifications.conditions.inside_vrchat"),
    ("Game Closed", "view.settings.notifications.notifications.conditions.outside_vrchat"),
    ("Always", "view.settings.notifications.notifications.conditions.always"),
];
pub const TTS_NAME: Options = &[
    ("username", "view.settings.notifications.notifications.text_to_speech.name_mode_username"),
    ("note", "view.settings.notifications.notifications.text_to_speech.name_mode_note"),
    (
        "usernameAndNote",
        "view.settings.notifications.notifications.text_to_speech.name_mode_username_and_note",
    ),
];
pub const WEBHOOK_FORMAT: Options = &[("generic", "ui.settings.webhook_generic"), ("discord", "ui.settings.webhook_discord")];
pub const HMD_START: Options = &[
    ("steamvr", "view.settings.vr.hmd_notifications.start_when_steamvr"),
    ("vrchatVrMode", "view.settings.vr.hmd_notifications.start_when_vrchat_vr_mode"),
];
pub const HMD_POSITION: Options = &[
    ("top", "view.settings.vr.hmd_notifications.position_top"),
    ("center", "view.settings.vr.hmd_notifications.position_center"),
    ("bottom", "view.settings.vr.hmd_notifications.position_bottom"),
];
pub const HMD_STYLE: Options = &[
    ("standard", "view.settings.vr.hmd_notifications.style_standard"),
    ("compact", "view.settings.vr.hmd_notifications.style_compact"),
];
#[cfg(target_os = "linux")]
pub const WRIST_BACKEND: Options = &[
    ("auto", "view.settings.vr.wrist_overlay.backend_auto"),
    ("wayvr", "view.settings.vr.wrist_overlay.backend_wayvr"),
    ("openxr", "view.settings.vr.wrist_overlay.backend_openxr"),
    ("openvr", "view.settings.vr.wrist_overlay.backend_openvr"),
];
#[cfg(not(target_os = "linux"))]
pub const WRIST_BACKEND: Options = &[
    ("auto", "view.settings.vr.wrist_overlay.backend_auto"),
    ("openxr", "view.settings.vr.wrist_overlay.backend_openxr"),
    ("openvr", "view.settings.vr.wrist_overlay.backend_openvr"),
];
pub const WRIST_START: Options = &[
    ("steamvr", "view.settings.vr.wrist_overlay.start_when_steamvr"),
    ("vrchatVrMode", "view.settings.vr.wrist_overlay.start_when_vrchat_vr_mode"),
];
pub const WRIST_BUTTON: Options = &[
    ("grip", "view.settings.vr.wrist_overlay.overlay_button_grip"),
    ("menu", "view.settings.vr.wrist_overlay.overlay_button_menu"),
];
pub const WRIST_HAND: Options = &[
    ("left", "view.settings.vr.wrist_overlay.display_on_left"),
    ("right", "view.settings.vr.wrist_overlay.display_on_right"),
    ("both", "view.settings.vr.wrist_overlay.display_on_both"),
];
pub const WRIST_SIZE: Options = &[
    ("compact", "view.settings.vr.wrist_overlay.size_compact"),
    ("normal", "view.settings.vr.wrist_overlay.size_normal"),
    ("large", "view.settings.vr.wrist_overlay.size_large"),
];
pub const CLEANUP: Options = &[
    ("Off", "view.settings.advanced.advanced.database_cleanup.auto_cleanup_off"),
    ("30", "view.settings.advanced.advanced.database_cleanup.auto_cleanup_30"),
    ("90", "view.settings.advanced.advanced.database_cleanup.auto_cleanup_90"),
    ("180", "view.settings.advanced.advanced.database_cleanup.auto_cleanup_180"),
    ("365", "view.settings.advanced.advanced.database_cleanup.auto_cleanup_365"),
];
