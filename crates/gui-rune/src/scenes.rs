//! The offline scenes, for looking at the design: `--scene <name>`.

use vrcx_0_gui_rune::{demo, features, Route, State};

/// A page with made-up people, for looking at the design offline.
fn demo_page(s: &mut State, route: Route) {
    demo::fill(s);
    s.route = route;
}

/// The gallery or inventory of a VRC+ account.
fn demo_gallery(s: &mut State, route: Route) {
    demo_page(s, route);
    features::gallery::demo_plus(s);
}

/// One of the groups pages' views.
fn demo_groups(s: &mut State, route: Route, name: &str) {
    demo_page(s, route);
    features::groups::scene(s, name);
}

/// A friend's profile in the dock, beside the feed.
fn demo_profile(s: &mut State) {
    demo_page(s, Route::Feed);
    features::profile::demo(s);
}

/// The status dialog or a tab of the profile editor over the demo page.
fn demo_self(s: &mut State, name: &str) {
    demo_page(s, Route::Feed);
    features::selfprofile::demo_dialog(s, name);
}

/// A maintenance dialog over the demo page.
fn demo_maintenance(s: &mut State, name: &str) {
    demo_page(s, Route::Feed);
    features::maintenance::demo(s, name);
}

/// A tool dialog over the tools page; `tool` may name one of its states.
fn demo_tool(s: &mut State, tool: &str) {
    demo_page(s, Route::Tools);
    features::tooldialogs::demo::show(s, tool);
}

/// The scene `demo-tool-<tool>`.
macro_rules! demo_tool {
    ($tool:literal) => {
        (concat!("demo-tool-", $tool), |s| demo_tool(s, $tool))
    };
}

/// Turns the app into one screen.
pub type Scene = fn(&mut State);

/// Every scene by name.
pub const SCENES: &[(&str, Scene)] = &[
    ("settings", |s| s.route = Route::Settings),
    ("login", |s| {
        s.signed_in = false;
        s.route = Route::Login;
    }),
    ("light", |s| s.dark = false),
    ("demo-now", |s| demo_page(s, Route::FriendLocations)),
    ("demo-activity", |s| demo_page(s, Route::Activity)),
    ("demo-journey", |s| {
        demo_page(s, Route::Activity);
        features::activity::demo_journey(s);
    }),
    ("demo-mutual", |s| demo_page(s, Route::ChartsMutual)),
    ("demo-mutual-dock-40", |s| {
        demo_page(s, Route::Feed);
        features::mutual::demo_dock(s, 40);
    }),
    ("demo-mutual-dock-150", |s| {
        demo_page(s, Route::Feed);
        features::mutual::demo_dock(s, 150);
    }),
    ("demo-mutual-person", |s| {
        demo_page(s, Route::Feed);
        features::mutual::demo_person(s);
    }),
    ("demo-instance", |s| demo_page(s, Route::PlayerList)),
    ("demo-timeline", |s| demo_page(s, Route::Feed)),
    ("demo-backdrop", |s| {
        demo_page(s, Route::Feed);
        vrcx_0_gui_rune::shell::demo_backdrop(s);
    }),
    ("demo-people", |s| demo_page(s, Route::FriendList)),
    ("demo-history", |s| demo_page(s, Route::FriendLog)),
    ("demo-moderation", |s| demo_page(s, Route::Moderation)),
    ("demo-my-groups", |s| demo_page(s, Route::MyGroups)),
    ("demo-calendar", |s| demo_groups(s, Route::MyGroups, "calendar")),
    ("demo-calendar-timeline", |s| demo_groups(s, Route::MyGroups, "timeline")),
    ("demo-group-moderation", |s| demo_page(s, Route::GroupModeration)),
    ("demo-group-logs", |s| demo_groups(s, Route::GroupModeration, "moderation-logs")),
    ("demo-reports", |s| demo_groups(s, Route::Tools, "reports")),
    ("demo-inbox", |s| demo_page(s, Route::Notification)),
    ("demo-invite", |s| {
        demo_page(s, Route::Notification);
        features::invites::demo_invite(s);
    }),
    ("demo-avatars", |s| demo_page(s, Route::MyAvatars)),
    ("demo-avatars-table", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatars::demo_table(s);
    }),
    ("demo-avatars-purchased", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatars::demo_purchased(s);
    }),
    ("demo-avatars-tags", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatars::demo_tags(s);
    }),
    ("demo-avatars-content", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatars::demo_content(s);
    }),
    ("demo-avatars-local", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatars::demo_local(s);
    }),
    ("demo-avatar", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatarview::demo_open(s);
    }),
    ("demo-avatar-wide", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatarview::demo_wide(s);
    }),
    ("demo-avatar-performance", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatarview::demo_performance(s);
    }),
    ("demo-avatar-gallery", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatarview::demo_gallery(s);
    }),
    ("demo-avatar-json", |s| {
        demo_page(s, Route::MyAvatars);
        features::avatarview::demo_json(s);
    }),
    ("demo-avatar-crop", |s| {
        demo_page(s, Route::MyAvatars);
        features::worldview::crop::sample(s);
    }),
    ("demo-boop", |s| {
        demo_page(s, Route::Notification);
        features::invites::demo_boop(s);
    }),
    ("demo-launch", |s| {
        demo_page(s, Route::Notification);
        features::invites::demo_launch(s);
    }),
    ("demo-past-instances", |s| {
        demo_page(s, Route::Notification);
        features::invites::demo_past_instances(s);
    }),
    ("demo-past-details", |s| {
        demo_page(s, Route::Notification);
        features::invites::demo_past_details(s);
    }),
    ("demo-picker", |s| {
        demo_page(s, Route::Notification);
        features::invites::demo_picker(s);
    }),
    ("demo-inbox-busy", |s| {
        demo_page(s, Route::Notification);
        features::inbox::demo_busy(s);
    }),
    ("demo-picture", |s| {
        demo_page(s, Route::Notification);
        features::inbox::demo_picture(s);
    }),
    ("demo-messages", |s| {
        demo_page(s, Route::Notification);
        features::invites::demo_messages(s);
    }),
    ("demo-visited", |s| demo_page(s, Route::InstanceHistory)),
    ("demo-visit", |s| {
        demo_page(s, Route::InstanceHistory);
        features::worlds::demo_visit(s);
    }),
    ("demo-visited-day", |s| {
        demo_page(s, Route::InstanceHistory);
        features::worlds::demo_day(s);
    }),
    ("demo-screenshots", |s| demo_page(s, Route::ScreenshotMetadata)),
    ("demo-screenshot-viewer", |s| {
        demo_page(s, Route::ScreenshotMetadata);
        features::media::demo_viewer(s);
    }),
    ("demo-gallery", |s| demo_gallery(s, Route::Gallery)),
    ("demo-inventory", |s| demo_gallery(s, Route::Inventory)),
    ("demo-gallery-crop", |s| {
        demo_gallery(s, Route::Gallery);
        features::gallery::demo_crop(s);
    }),
    ("demo-world-crop", |s| {
        demo_page(s, Route::FriendLocations);
        features::worldview::demo_open(s);
        features::worldview::crop::sample(s);
    }),
    ("demo-discover", |s| demo_page(s, Route::Search)),
    ("demo-recent", |s| demo_page(s, Route::BrowseHistory)),
    ("demo-settings", |s| demo_page(s, Route::Settings)),
    ("demo-sessions", |s| demo_page(s, Route::GameLog)),
    ("demo-sessions-table", |s| {
        demo_page(s, Route::GameLog);
        features::sessions::demo_table(s);
    }),
    ("demo-favorite-friends", |s| demo_page(s, Route::FavoriteFriends)),
    ("demo-favorite-worlds", |s| demo_page(s, Route::FavoriteWorlds)),
    ("demo-assistant", |s| {
        demo_page(s, Route::FriendLocations);
        features::assistant::demo(s);
        s.assistant.open = true;
    }),
    ("demo-profile", demo_profile),
    ("demo-profile-wide", |s| {
        demo_profile(s);
        s.ui.detail_wide = true;
    }),
    ("demo-group", |s| {
        demo_page(s, Route::FriendLocations);
        features::groupview::demo(s);
    }),
    ("demo-group-wide", |s| {
        demo_page(s, Route::FriendLocations);
        features::groupview::demo(s);
        s.ui.detail_wide = true;
    }),
    ("demo-world", |s| {
        demo_page(s, Route::FriendLocations);
        features::worldview::demo_open(s);
    }),
    ("demo-world-wide", |s| {
        demo_page(s, Route::FriendLocations);
        features::worldview::demo_open(s);
        s.ui.detail_wide = true;
    }),
    ("collapsed", |s| s.nav_collapsed = true),
    ("demo-self-status", |s| demo_self(s, "status")),
    ("demo-self-details", |s| demo_self(s, "details")),
    ("demo-self-pictures", |s| demo_self(s, "pictures")),
    ("demo-self-decorations", |s| demo_self(s, "decorations")),
    ("demo-self-background", |s| demo_self(s, "background")),
    ("demo-self-badges", |s| demo_self(s, "badges")),
    ("demo-self-settings", |s| demo_self(s, "settings")),
    ("demo-self-account", |s| demo_self(s, "account")),
    demo_tool!("app-launcher"),
    demo_tool!("llm-endpoints"),
    demo_tool!("offline-record"),
    demo_tool!("presence-schedule"),
    demo_tool!("presence-room-rules"),
    demo_tool!("presence-invite-requests"),
    demo_tool!("discord-names"),
    demo_tool!("export-notes"),
    demo_tool!("export-friend-list"),
    demo_tool!("export-own-avatars"),
    demo_tool!("purchase-history"),
    demo_tool!("app-launcher.loading"),
    demo_tool!("app-launcher.error"),
    demo_tool!("app-launcher.empty"),
    demo_tool!("app-launcher.confirm"),
    demo_tool!("llm-endpoints.loading"),
    demo_tool!("llm-endpoints.error"),
    demo_tool!("llm-endpoints.empty"),
    demo_tool!("llm-endpoints.confirm"),
    demo_tool!("llm-endpoints.edit"),
    demo_tool!("llm-endpoints.menu"),
    demo_tool!("offline-record.loading"),
    demo_tool!("offline-record.error"),
    demo_tool!("offline-record.connected"),
    demo_tool!("offline-record.confirm"),
    demo_tool!("offline-record.events"),
    demo_tool!("offline-record.relogin"),
    demo_tool!("offline-record.qr"),
    demo_tool!("offline-record.toast"),
    demo_tool!("presence-schedule.loading"),
    demo_tool!("presence-schedule.error"),
    demo_tool!("presence-schedule.empty"),
    demo_tool!("presence-schedule.menu"),
    demo_tool!("presence-schedule.menu2"),
    demo_tool!("presence-room-rules.empty"),
    demo_tool!("presence-room-rules.menu"),
    demo_tool!("presence-room-rules.groups"),
    demo_tool!("presence-invite-requests.loading"),
    demo_tool!("presence-invite-requests.error"),
    demo_tool!("presence-invite-requests.menu"),
    demo_tool!("export-notes.loading"),
    demo_tool!("export-notes.error"),
    demo_tool!("export-notes.empty"),
    demo_tool!("export-notes.picture"),
    demo_tool!("export-notes.running"),
    demo_tool!("export-friend-list.loading"),
    demo_tool!("export-friend-list.error"),
    demo_tool!("purchase-history.loading"),
    demo_tool!("purchase-history.error"),
    demo_tool!("purchase-history.empty"),
    demo_tool!("purchase-history.menu"),
    demo_tool!("purchase-history.transactions"),
    ("demo-m-backup", |s| demo_maintenance(s, "backup")),
    ("demo-m-restore", |s| demo_maintenance(s, "restore")),
    ("demo-m-updater", |s| demo_maintenance(s, "updater")),
    ("demo-m-data-dir", |s| demo_maintenance(s, "data-dir")),
    ("demo-m-data-dir-choice", |s| demo_maintenance(s, "data-dir-choice")),
    ("demo-m-registry", |s| demo_maintenance(s, "registry")),
    ("demo-m-changelog", |s| demo_maintenance(s, "changelog")),
    ("demo-m-config", |s| demo_maintenance(s, "config")),
    ("demo-m-launch", |s| demo_maintenance(s, "launch")),
    ("demo-m-about", |s| demo_maintenance(s, "about")),
    ("demo-m-licences", |s| demo_maintenance(s, "licences")),
    ("demo-m-upgrade", |s| demo_maintenance(s, "upgrade")),
    ("demo-m-legacy", |s| demo_maintenance(s, "legacy")),
    ("demo-m-upgrade-failed", |s| demo_maintenance(s, "upgrade-failed")),
    ("demo-m-newer", |s| demo_maintenance(s, "newer")),
    ("demo-m-cards", |s| demo_maintenance(s, "cards")),
    ("demo-m-sqlite", |s| demo_maintenance(s, "sqlite")),
    ("demo-m-refused", |s| demo_maintenance(s, "refused")),
];
