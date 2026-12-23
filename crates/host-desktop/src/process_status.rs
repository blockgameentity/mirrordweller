#[cfg(windows)]
use std::num::NonZeroUsize;

#[cfg(not(target_os = "linux"))]
use sysinfo::ProcessRefreshKind;
use sysinfo::{Pid, ProcessesToUpdate, System};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};

#[cfg(target_os = "linux")]
mod linux;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VrcProcessStatus {
    pub is_game_running: bool,
    pub is_steamvr_running: bool,
}

pub struct ProcessStatusDetector {
    #[cfg(target_os = "linux")]
    names: linux::ProcessNames,
    #[cfg(not(target_os = "linux"))]
    sys: System,
    #[cfg(windows)]
    process_handles: ProcessHandleCache<WindowsProcessHandle>,
}

impl ProcessStatusDetector {
    pub fn new() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            names: linux::ProcessNames::new(),
            #[cfg(not(target_os = "linux"))]
            sys: System::new().expect("sysinfo supports this platform"),
            #[cfg(windows)]
            process_handles: ProcessHandleCache::default(),
        }
    }

    pub fn detect(&mut self) -> VrcProcessStatus {
        #[cfg(windows)]
        {
            let cached_status = self
                .process_handles
                .retain_running(WindowsProcessHandle::is_running);
            if cached_status.is_game_running && cached_status.is_steamvr_running {
                return cached_status;
            }

            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            self.process_handles.update_from_processes(
                self.sys
                    .processes()
                    .values()
                    .map(|process| (process.pid(), process.name().to_string_lossy())),
                WindowsProcessHandle::open,
            )
        }

        #[cfg(target_os = "linux")]
        {
            self.names.status()
        }

        #[cfg(not(any(windows, target_os = "linux")))]
        {
            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            detect_process_status_from_names(
                self.sys
                    .processes()
                    .values()
                    .map(|process| process.name().to_string_lossy()),
            )
        }
    }
}

#[cfg(any(windows, test))]
struct ProcessHandleCache<H> {
    game: Option<H>,
    steamvr: Option<H>,
}

#[cfg(any(windows, test))]
impl<H> ProcessHandleCache<H> {
    fn retain_running(&mut self, mut is_running: impl FnMut(&H) -> bool) -> VrcProcessStatus {
        self.game = self.game.take().filter(|handle| is_running(handle));
        self.steamvr = self.steamvr.take().filter(|handle| is_running(handle));
        VrcProcessStatus {
            is_game_running: self.game.is_some(),
            is_steamvr_running: self.steamvr.is_some(),
        }
    }

    fn update_from_processes<I, S>(
        &mut self,
        processes: I,
        mut open_handle: impl FnMut(Pid) -> Option<H>,
    ) -> VrcProcessStatus
    where
        I: IntoIterator<Item = (Pid, S)>,
        S: AsRef<str>,
    {
        let mut status = VrcProcessStatus {
            is_game_running: self.game.is_some(),
            is_steamvr_running: self.steamvr.is_some(),
        };

        for (pid, name) in processes {
            let name = name.as_ref();
            if is_vrchat_process_name(name) {
                status.is_game_running = true;
                if self.game.is_none() {
                    self.game = open_handle(pid);
                }
            }
            if is_steamvr_process_name(name) {
                status.is_steamvr_running = true;
                if self.steamvr.is_none() {
                    self.steamvr = open_handle(pid);
                }
            }
            if self.game.is_some() && self.steamvr.is_some() {
                break;
            }
        }

        status
    }
}

#[cfg(any(windows, test))]
impl<H> Default for ProcessHandleCache<H> {
    fn default() -> Self {
        Self {
            game: None,
            steamvr: None,
        }
    }
}

#[cfg(windows)]
struct WindowsProcessHandle {
    handle: NonZeroUsize,
}

#[cfg(windows)]
impl WindowsProcessHandle {
    fn open(pid: Pid) -> Option<Self> {
        let handle = unsafe { OpenProcess(SYNCHRONIZE, false.into(), pid.as_u32()) };
        NonZeroUsize::new(handle as usize).map(|handle| Self { handle })
    }

    fn is_running(&self) -> bool {
        unsafe { WaitForSingleObject(self.handle.get() as HANDLE, 0) == WAIT_TIMEOUT }
    }
}

#[cfg(windows)]
impl Drop for WindowsProcessHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle.get() as HANDLE);
        }
    }
}

impl Default for ProcessStatusDetector {
    fn default() -> Self {
        Self::new()
    }
}

pub fn detect_process_status() -> VrcProcessStatus {
    ProcessStatusDetector::new().detect()
}

pub fn detect_game_running() -> bool {
    detect_process_status().is_game_running
}

pub fn detect_steamvr_running() -> bool {
    detect_process_status().is_steamvr_running
}

pub fn vrchat_process_ids() -> Vec<u32> {
    let mut sys = System::new().expect("sysinfo supports this platform");
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .filter(|process| is_vrchat_process_name(&process.name().to_string_lossy()))
        .map(|process| process.pid().as_u32())
        .collect()
}

#[cfg(target_os = "linux")]
pub fn linux_vrchat_process_id() -> Option<u32> {
    select_linux_vrchat_process_id(vrchat_process_ids(), |process_id| {
        std::fs::read(format!("/proc/{process_id}/environ")).ok()
    })
}

#[cfg(any(target_os = "linux", test))]
fn select_linux_vrchat_process_id(
    process_ids: Vec<u32>,
    mut read_environment: impl FnMut(u32) -> Option<Vec<u8>>,
) -> Option<u32> {
    const VRCHAT_COMPATDATA_MARKER: &[u8] = b"compatdata/438100";

    process_ids
        .iter()
        .copied()
        .find(|process_id| {
            read_environment(*process_id).is_some_and(|environment| {
                environment
                    .windows(VRCHAT_COMPATDATA_MARKER.len())
                    .any(|window| window == VRCHAT_COMPATDATA_MARKER)
            })
        })
        .or_else(|| process_ids.first().copied())
}

pub fn detect_legacy_vrcx_running() -> bool {
    let mut sys = System::new().expect("sysinfo supports this platform");
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .any(|process| is_legacy_vrcx_process_name(&process.name().to_string_lossy()))
}

pub fn is_process_running(pid: u32) -> bool {
    let mut sys = System::new().expect("sysinfo supports this platform");
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.process(Pid::from_u32(pid)).is_some()
}

fn is_legacy_vrcx_process_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("VRCX.exe") || name.eq_ignore_ascii_case("VRCX")
}

#[cfg(any(not(any(windows, target_os = "linux")), test))]
fn detect_process_status_from_names<I, S>(names: I) -> VrcProcessStatus
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut status = VrcProcessStatus::default();
    for name in names {
        let name = name.as_ref();
        if !status.is_game_running && is_vrchat_process_name(name) {
            status.is_game_running = true;
        }
        if !status.is_steamvr_running && is_steamvr_process_name(name) {
            status.is_steamvr_running = true;
        }
        if status.is_game_running && status.is_steamvr_running {
            break;
        }
    }
    status
}

#[cfg(target_os = "linux")]
fn is_vrchat_process_name(name: &str) -> bool {
    name == "VRChat.exe"
}

#[cfg(not(target_os = "linux"))]
fn is_vrchat_process_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("VRChat.exe") || name.eq_ignore_ascii_case("VRChat")
}

#[cfg(target_os = "linux")]
fn is_steamvr_process_name(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "vrmonitor" | "vrserver" | "vrserver.exe" | "vrcompositor" | "monado-service"
    ) || normalized.ends_with("wivrn-server")
}

#[cfg(not(target_os = "linux"))]
fn is_steamvr_process_name(name: &str) -> bool {
    name.as_bytes()
        .get(.."vrserver".len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"vrserver"))
}

#[cfg(test)]
mod tests;
