//! Finding the game and SteamVR among hundreds of processes, once a second.
//!
//! Reading what every process and thread is doing took a thirtieth of a core on a
//! busy desktop. A name is one short file and rarely changes, so only processes
//! that are new, matched or due for another look have theirs read.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use super::{is_steamvr_process_name, is_vrchat_process_name, VrcProcessStatus};

/// A new process still carries its parent's name until it has started its own program.
const SETTLING: u32 = 5;
/// Scans between two looks at every name, for a number that was given out again.
const REREAD: u32 = 30;

struct Seen {
    scan: u32,
    looks: u32,
    game: bool,
    steamvr: bool,
}

pub(super) struct ProcessNames {
    root: PathBuf,
    seen: HashMap<u32, Seen>,
    scan: u32,
}

impl ProcessNames {
    pub(super) fn new() -> Self {
        Self::at("/proc")
    }

    fn at(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            seen: HashMap::new(),
            scan: 0,
        }
    }

    pub(super) fn status(&mut self) -> VrcProcessStatus {
        self.scan = self.scan.wrapping_add(1);
        let scan = self.scan;
        let mut status = VrcProcessStatus::default();
        let entries = match std::fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) => {
                tracing::warn!(%error, "could not list the running processes");
                return status;
            }
        };
        for entry in entries.flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|it| it.parse().ok()) else {
                continue;
            };
            let seen = self.seen.entry(pid).or_insert(Seen {
                scan,
                looks: 0,
                game: false,
                steamvr: false,
            });
            seen.scan = scan;
            if seen.looks < SETTLING || seen.game || seen.steamvr || scan % REREAD == 0 {
                seen.looks = seen.looks.saturating_add(1);
                let name = name_of(&self.root, pid).unwrap_or_default();
                seen.game = is_vrchat_process_name(&name);
                seen.steamvr = is_steamvr_process_name(&name);
            }
            status.is_game_running |= seen.game;
            status.is_steamvr_running |= seen.steamvr;
        }
        self.seen.retain(|_, seen| seen.scan == scan);
        status
    }
}

/// The name, or `None` when the process has ended since it was listed.
fn name_of(root: &Path, pid: u32) -> Option<String> {
    // The kernel keeps fifteen bytes of it.
    let mut name = [0; 64];
    let mut file = std::fs::File::open(root.join(pid.to_string()).join("comm")).ok()?;
    let read = file.read(&mut name).ok()?;
    Some(String::from_utf8_lossy(&name[..read]).trim_end().to_owned())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static FOLDERS: AtomicU32 = AtomicU32::new(0);

    /// A stand-in for /proc, gone with the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let own = FOLDERS.fetch_add(1, Ordering::Relaxed);
            let name = format!("vrcx-0-processes-{}-{own}", std::process::id());
            let path = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&path).expect("a folder");
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn name(root: &Path, pid: u32, name: &str) {
        let folder = root.join(pid.to_string());
        std::fs::create_dir_all(&folder).expect("a process folder");
        std::fs::write(folder.join("comm"), format!("{name}\n")).expect("a process name");
    }

    #[test]
    fn a_game_is_found_as_it_starts_and_missed_once_it_ends() {
        let root = Folder::new();
        name(&root.0, 1, "init");
        std::fs::create_dir(root.0.join("sys")).expect("a folder that is no process");
        let mut names = ProcessNames::at(&root.0);
        assert_eq!(names.status(), VrcProcessStatus::default());

        // Forked first, its own program a moment later.
        name(&root.0, 40, "steam");
        assert!(!names.status().is_game_running);
        name(&root.0, 40, "VRChat.exe");
        name(&root.0, 41, "vrserver");
        let both = VrcProcessStatus {
            is_game_running: true,
            is_steamvr_running: true,
        };
        for _ in 0..SETTLING * 2 {
            assert_eq!(names.status(), both);
        }

        std::fs::remove_dir_all(root.0.join("40")).expect("the game ends");
        assert!(!names.status().is_game_running);
        assert!(names.status().is_steamvr_running);
    }

    #[test]
    fn a_number_given_out_again_is_noticed() {
        let root = Folder::new();
        name(&root.0, 7, "bash");
        let mut names = ProcessNames::at(&root.0);
        for _ in 0..SETTLING {
            names.status();
        }
        name(&root.0, 7, "VRChat.exe");
        assert!((0..REREAD).any(|_| names.status().is_game_running));
    }
}
