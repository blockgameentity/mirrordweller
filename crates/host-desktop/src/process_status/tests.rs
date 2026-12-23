use super::{
    detect_process_status_from_names, is_legacy_vrcx_process_name, is_steamvr_process_name,
    is_vrchat_process_name, select_linux_vrchat_process_id, ProcessHandleCache,
};
use sysinfo::Pid;

#[cfg(target_os = "linux")]
const STEAMVR_PROCESS_FIXTURE: &str = "vrmonitor";

#[cfg(not(target_os = "linux"))]
const STEAMVR_PROCESS_FIXTURE: &str = "vrserver.exe";

#[test]
#[cfg(target_os = "linux")]
fn linux_vrchat_process_name_matches_vue_electron_host() {
    assert!(is_vrchat_process_name("VRChat.exe"));
    assert!(!is_vrchat_process_name("VRChat"));
}

#[test]
#[cfg(target_os = "linux")]
fn linux_steamvr_process_name_matches_vue_electron_host() {
    assert!(is_steamvr_process_name("vrmonitor"));
    assert!(is_steamvr_process_name("vrserver"));
    assert!(is_steamvr_process_name("VRServer.exe"));
    assert!(is_steamvr_process_name("vrcompositor"));
    assert!(is_steamvr_process_name("monado-service"));
    assert!(is_steamvr_process_name("WiVRn-wivrn-server"));
}

#[test]
#[cfg(not(target_os = "linux"))]
fn non_linux_vrchat_process_name_matches_game_process_only() {
    assert!(is_vrchat_process_name("VRChat.exe"));
    assert!(is_vrchat_process_name("vrchat.exe"));
    assert!(is_vrchat_process_name("VRChat"));
    assert!(!is_vrchat_process_name("VRChatHelper.exe"));
    assert!(is_steamvr_process_name("vrserver"));
    assert!(is_steamvr_process_name("vrserver.exe"));
    assert!(is_steamvr_process_name("VRServer.exe"));
}

#[test]
fn detects_combined_status_from_process_names() {
    let status = detect_process_status_from_names(["VRChat.exe", STEAMVR_PROCESS_FIXTURE]);
    assert!(status.is_game_running);
    assert!(status.is_steamvr_running);
}

#[test]
fn initial_discovery_tracks_targets_started_before_app() {
    let game_pid = Pid::from_u32(10);
    let steamvr_pid = Pid::from_u32(20);
    let mut cache = ProcessHandleCache::default();

    let cached_status = cache.retain_running(|_: &u32| true);
    assert!(!cached_status.is_game_running);
    assert!(!cached_status.is_steamvr_running);

    let status = cache.update_from_processes(
        [
            (game_pid, "VRChat.exe"),
            (steamvr_pid, STEAMVR_PROCESS_FIXTURE),
        ],
        |pid| Some(pid.as_u32()),
    );

    assert!(status.is_game_running);
    assert!(status.is_steamvr_running);
    assert_eq!(cache.game, Some(game_pid.as_u32()));
    assert_eq!(cache.steamvr, Some(steamvr_pid.as_u32()));
}

#[test]
fn missing_target_keeps_discovery_enabled_until_it_starts() {
    let game_pid = Pid::from_u32(10);
    let steamvr_pid = Pid::from_u32(20);
    let mut cache = ProcessHandleCache::default();

    let initial = cache.update_from_processes([(game_pid, "VRChat.exe")], |pid| Some(pid.as_u32()));
    assert!(initial.is_game_running);
    assert!(!initial.is_steamvr_running);

    let cached_status = cache.retain_running(|_: &u32| true);
    assert!(cached_status.is_game_running);
    assert!(!cached_status.is_steamvr_running);

    let status = cache.update_from_processes([(steamvr_pid, STEAMVR_PROCESS_FIXTURE)], |pid| {
        Some(pid.as_u32())
    });

    assert!(status.is_game_running);
    assert!(status.is_steamvr_running);
    assert_eq!(cache.game, Some(game_pid.as_u32()));
    assert_eq!(cache.steamvr, Some(steamvr_pid.as_u32()));
}

#[test]
fn exited_target_is_rediscovered_in_the_same_poll() {
    let old_game_pid = Pid::from_u32(10);
    let new_game_pid = Pid::from_u32(11);
    let steamvr_pid = Pid::from_u32(20);
    let mut cache = ProcessHandleCache {
        game: Some(old_game_pid.as_u32()),
        steamvr: Some(steamvr_pid.as_u32()),
    };

    let cached_status = cache.retain_running(|pid| *pid != old_game_pid.as_u32());
    assert!(!cached_status.is_game_running);
    assert!(cached_status.is_steamvr_running);

    let status =
        cache.update_from_processes([(new_game_pid, "VRChat.exe")], |pid| Some(pid.as_u32()));

    assert!(status.is_game_running);
    assert!(status.is_steamvr_running);
    assert_eq!(cache.game, Some(new_game_pid.as_u32()));
    assert_eq!(cache.steamvr, Some(steamvr_pid.as_u32()));
}

#[test]
fn failed_handle_open_preserves_snapshot_status_without_caching() {
    let game_pid = Pid::from_u32(10);
    let steamvr_pid = Pid::from_u32(20);
    let mut cache = ProcessHandleCache::<u32>::default();

    let status = cache.update_from_processes(
        [
            (game_pid, "VRChat.exe"),
            (steamvr_pid, STEAMVR_PROCESS_FIXTURE),
        ],
        |_| None,
    );

    assert!(status.is_game_running);
    assert!(status.is_steamvr_running);
    assert!(cache.game.is_none());
    assert!(cache.steamvr.is_none());

    let cached_status = cache.retain_running(|_| true);
    assert!(!cached_status.is_game_running);
    assert!(!cached_status.is_steamvr_running);
}

#[test]
#[cfg(windows)]
fn windows_process_handle_detects_current_process() {
    let handle = super::WindowsProcessHandle::open(Pid::from_u32(std::process::id())).unwrap();
    assert!(handle.is_running());
}

#[test]
#[cfg(windows)]
fn windows_process_handle_detects_process_exit() {
    let mut child = std::process::Command::new("cmd.exe")
        .args(["/D", "/C", "ping.exe -n 2 127.0.0.1 >NUL"])
        .spawn()
        .unwrap();
    let handle = super::WindowsProcessHandle::open(Pid::from_u32(child.id())).unwrap();

    assert!(handle.is_running());
    assert!(child.wait().unwrap().success());
    assert!(!handle.is_running());
}

#[test]
#[cfg(target_os = "linux")]
fn linux_detector_does_not_keep_proc_stat_files_open() {
    let mut detector = super::ProcessStatusDetector::new();
    detector.detect();
    let stat_fds = std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
        .filter(|target| {
            target.starts_with("/proc") && target.file_name().is_some_and(|name| name == "stat")
        })
        .count();
    assert_eq!(stat_fds, 0);
}

#[test]
fn legacy_vrcx_process_name_does_not_match_vrcx_zero() {
    assert!(is_legacy_vrcx_process_name("VRCX.exe"));
    assert!(is_legacy_vrcx_process_name("vrcx"));
    assert!(!is_legacy_vrcx_process_name("VRCX-0.exe"));
}

#[test]
fn linux_launch_prefers_the_vrchat_proton_process() {
    let selected = select_linux_vrchat_process_id(vec![10, 20], |process_id| match process_id {
        10 => Some(b"WINEPREFIX=/games/compatdata/123/pfx\0".to_vec()),
        20 => Some(b"WINEPREFIX=/games/compatdata/438100/pfx\0".to_vec()),
        _ => None,
    });

    assert_eq!(selected, Some(20));
}

#[test]
fn linux_launch_falls_back_to_the_first_vrchat_process() {
    let selected = select_linux_vrchat_process_id(vec![10, 20], |_| None);

    assert_eq!(selected, Some(10));
}
