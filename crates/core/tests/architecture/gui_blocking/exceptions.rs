/// (file, function, why it may block outside an offloader)
pub(super) const EXCEPTIONS: &[(&str, &str, &str)] = &[
    (
        "features/avatars/picture.rs",
        "read",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/worldview/image.rs",
        "check",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/mod.rs",
        "find",
        "A manifest of a few kilobytes in the temporary folder.",
    ),
    (
        "features/desktop/update/fetch.rs",
        "download",
        "curl's headers and messages: a few hundred bytes.",
    ),
    (
        "features/desktop/update/fetch.rs",
        "run",
        "curl's headers, a few hundred bytes, a few times a second.",
    ),
    (
        "features/activity/journey_load.rs",
        "decode",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/command/history.rs",
        "read",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/command/history.rs",
        "record_in",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/gallery/crop/mod.rs",
        "png",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/gallery/intake.rs",
        "take_file",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/gallery/intake.rs",
        "encode",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/invites/common.rs",
        "read_image",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/maintenance/about.rs",
        "read_manifest",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/media/print.rs",
        "render",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/themes/local.rs",
        "read",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/restart.rs",
        "spawn_replacement",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/settings/autostart.rs",
        "register",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/settings/autostart.rs",
        "reg",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/settings/custom/deeplink.rs",
        "status",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/settings/custom/deeplink.rs",
        "repair",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/settings/custom/deeplink.rs",
        "javascript",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/install.rs",
        "replace_appimage",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/install.rs",
        "executable",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/install.rs",
        "named",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/install.rs",
        "package",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/install.rs",
        "windows",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/install.rs",
        "macos",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/install.rs",
        "unpack",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/install.rs",
        "swap",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/install.rs",
        "swap_as_admin",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/minisign.rs",
        "prehash",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/update/minisign.rs",
        "verify_file",
        "Only runs inside a `Backend::blocking` or `spawn_blocking` closure.",
    ),
    (
        "features/desktop/notify.rs",
        "command",
        "Builds a command that the caller only spawns.",
    ),
    (
        "features/desktop/update/fetch.rs",
        "command",
        "Builds a command that the caller only spawns.",
    ),
    (
        "features/desktop/startup.rs",
        "quarantine",
        "Before the window opens or while the app exits: nothing is left to freeze.",
    ),
    (
        "features/desktop/mode.rs",
        "quit",
        "Before the window opens or while the app exits: nothing is left to freeze.",
    ),
    (
        "features/desktop/update/mod.rs",
        "clean",
        "Before the window opens or while the app exits: nothing is left to freeze.",
    ),
    (
        "features/desktop/update/mod.rs",
        "drop",
        "Before the window opens or while the app exits: nothing is left to freeze.",
    ),
    (
        "features/maintenance/sandbox.rs",
        "isolated",
        "Test support, compiled only under `cfg(test)`.",
    ),
    (
        "features/maintenance/sandbox.rs",
        "close",
        "Test support, compiled only under `cfg(test)`.",
    ),
    (
        "backend/tasks.rs",
        "block_on",
        "The executor's join, which uses `block_in_place` on a worker.",
    ),
    (
        "backend/tasks.rs",
        "join",
        "The executor's join, which uses `block_in_place` on a worker.",
    ),
    (
        "features/media/actions.rs",
        "open_folder",
        "Only runs inside `run`, which hands the closure to `Backend::blocking`.",
    ),
    (
        "launch/android.rs",
        "release",
        "Runs before a recreated activity has a window, which needs the profile this lets go of.",
    ),
];
