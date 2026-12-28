//! Drawing off screen without holding up a headset.
//!
//! Each start and end of a program on an NVIDIA GPU takes a lock of the whole
//! driver, and a VR compositor's frames wait for it. Screenshots come one process
//! at a time, so while VR runs they are drawn by Mesa's driver for the CPU.

#[cfg(target_os = "linux")]
mod linux {
    use std::path::{Path, PathBuf};

    /// What the user picks a Vulkan driver with, newest first.
    const CHOICES: [&str; 2] = ["VK_DRIVER_FILES", "VK_ICD_FILENAMES"];

    const DRIVER_DIRS: [&str; 4] = [
        "/run/opengl-driver/share/vulkan/icd.d",
        "/etc/vulkan/icd.d",
        "/usr/local/share/vulkan/icd.d",
        "/usr/share/vulkan/icd.d",
    ];

    /// Compositors of Monado, WiVRn and SteamVR. The kernel cuts names to 15 bytes.
    const COMPOSITORS: [&str; 3] = ["monado-service", "wivrn-server", "vrcompositor"];

    pub fn is_compositor(comm: &str) -> bool {
        // Wrapped programs on NixOS are called ".name-wrapped".
        let name = comm.trim_end().trim_start_matches('.');
        COMPOSITORS.iter().any(|known| name.starts_with(known))
    }

    fn vr_runs() -> bool {
        let Ok(processes) = std::fs::read_dir("/proc") else {
            return false;
        };
        processes
            .flatten()
            .filter_map(|process| std::fs::read_to_string(process.path().join("comm")).ok())
            .any(|comm| is_compositor(&comm))
    }

    pub fn cpu_driver(dirs: &[impl AsRef<Path>]) -> Option<PathBuf> {
        dirs.iter()
            .filter_map(|dir| std::fs::read_dir(dir).ok())
            .flat_map(|files| files.flatten())
            .map(|file| file.path())
            .find(|path| {
                let name = path.file_name().and_then(|name| name.to_str());
                // 32-bit drivers lie next to the 64-bit ones.
                name.is_some_and(|name| {
                    name.starts_with("lvp_icd")
                        && name.ends_with(".json")
                        && (name == "lvp_icd.json" || name.contains(std::env::consts::ARCH))
                })
            })
    }

    pub fn spare_headset() {
        if CHOICES.iter().any(|name| std::env::var_os(name).is_some()) || !vr_runs() {
            return;
        }
        if let Some(driver) = cpu_driver(&DRIVER_DIRS) {
            eprintln!("VR is running: drawing off screen on the CPU, not the GPU");
            std::env::set_var(CHOICES[0], driver);
        }
    }
}

/// Call before the first thread starts, and only when nothing is shown in a window.
pub fn spare_headset() {
    #[cfg(target_os = "linux")]
    linux::spare_headset();
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::linux::{cpu_driver, is_compositor};

    #[test]
    fn knows_compositors_by_their_cut_names() {
        assert!(is_compositor("monado-service\n"));
        assert!(is_compositor(".monado-service\n"));
        assert!(is_compositor("vrcompositor\n"));
        assert!(!is_compositor("monado-ctl\n"));
        assert!(!is_compositor("mirrordweller\n"));
    }

    #[test]
    fn finds_the_cpu_driver_of_this_architecture() {
        let dir = std::env::temp_dir().join(format!("icd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["nvidia_icd.json", "lvp_icd.other.json"] {
            std::fs::write(dir.join(name), "{}").unwrap();
        }
        assert_eq!(cpu_driver(&[&dir]), None);
        let ours = dir.join(format!("lvp_icd.{}.json", std::env::consts::ARCH));
        std::fs::write(&ours, "{}").unwrap();
        assert_eq!(cpu_driver(&[&dir]), Some(ours));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
