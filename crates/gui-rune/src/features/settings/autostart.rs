//! "Start at system startup": the login entry that launches Mirrordweller with
//! `--autostart`, under the same names the previous build registered.

use std::path::Path;

use vrcx_0_runtime_host_desktop::AutostartPlatform;

use super::hydrate;
use crate::backend::Host;
use crate::state::State;

/// What the entry is registered as. It keeps the earlier name, so an entry made
/// before the rename is updated instead of starting a second copy.
const NAME: &str = "VRCX-0";
const KEY: &str = "StartAtWindowsStartup";

struct Platform;

impl AutostartPlatform for Platform {
    fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        let exe = std::env::var_os("APPIMAGE")
            .map(std::path::PathBuf::from)
            .map_or_else(std::env::current_exe, Ok)
            .map_err(|error| format!("find the program: {error}"))?;
        register(&exe, enabled)
    }
}

/// Writes the startup entry again for someone who asked for one, as the app did at every
/// launch: the program may have moved. It never removes or adds one unasked.
pub fn sync(host: &Host) -> Result<(), String> {
    if wanted(host.try_config_bool(KEY, false)) {
        Platform.set_enabled(true)?;
    }
    Ok(())
}

fn wanted(stored: Option<bool>) -> bool {
    stored == Some(true)
}

pub fn set(s: &mut State, enabled: bool) {
    let previous = s.features.settings.prefs.put(KEY, enabled.to_string());
    hydrate::apply(s);
    s.backend.blocking(
        "appSetStartup",
        move |host| {
            host.set_autostart_preference(&Platform, enabled).map_err(|error| error.to_string())
        },
        move |s, result, _tx| match result {
            Ok(applied) => {
                s.features.settings.prefs.put(KEY, applied.to_string());
                hydrate::apply(s);
            }
            Err(error) => {
                s.features.settings.prefs.restore(KEY, previous);
                hydrate::apply(s);
                s.ui.toasts.error(error);
            }
        },
    );
}

#[cfg(target_os = "linux")]
fn register(exe: &Path, enabled: bool) -> Result<(), String> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".config")))
        .ok_or("No home folder to write the startup entry to.")?;
    let file = config.join("autostart").join(format!("{NAME}.desktop"));
    if !enabled {
        return match std::fs::remove_file(&file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("remove the startup entry: {error}"))
            }
            _ => Ok(()),
        };
    }
    let folder = file.parent().ok_or("No startup folder.")?;
    std::fs::create_dir_all(folder).map_err(|error| format!("create the startup folder: {error}"))?;
    std::fs::write(&file, desktop_entry(exe))
        .map_err(|error| format!("write the startup entry: {error}"))
}

/// The Exec line quotes the path, as the desktop entry format requires.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn desktop_entry(exe: &Path) -> String {
    let path = exe
        .to_string_lossy()
        .replace('\\', "\\\\\\\\")
        .replace('"', "\\\\\"")
        .replace('`', "\\\\`")
        .replace('$', "\\\\$")
        .replace('%', "%%");
    format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName={}\nExec=\"{path}\" --autostart\nStartupNotify=false\nTerminal=false\n",
        crate::TITLE
    )
}

/// `reg`, without the console window it would flash up from a windowed app.
#[cfg(target_os = "windows")]
pub(super) fn reg() -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = std::process::Command::new("reg");
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(target_os = "windows")]
fn register(exe: &Path, enabled: bool) -> Result<(), String> {
    const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut command = reg();
    if enabled {
        let value = format!("\"{}\" --autostart", exe.display());
        command.args(["add", RUN, "/v", NAME, "/t", "REG_SZ", "/d", &value, "/f"]);
    } else {
        let present = reg()
            .args(["query", RUN, "/v", NAME])
            .output()
            .map_err(|error| format!("read the startup entry: {error}"))?;
        if !present.status.success() {
            return Ok(());
        }
        command.args(["delete", RUN, "/v", NAME, "/f"]);
    }
    let done = command.output().map_err(|error| format!("change the startup entry: {error}"))?;
    if done.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&done.stderr).into_owned())
    }
}

/// Phones start no app at sign-in.
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn register(_exe: &Path, _enabled: bool) -> Result<(), String> {
    Err("starting with the system is not possible on this device".into())
}

#[cfg(target_os = "macos")]
fn register(exe: &Path, enabled: bool) -> Result<(), String> {
    let home = std::env::var_os("HOME").ok_or("No home folder.")?;
    let file = Path::new(&home).join("Library/LaunchAgents").join(format!("{NAME}.plist"));
    if !enabled {
        return match std::fs::remove_file(&file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("remove the startup entry: {error}"))
            }
            _ => Ok(()),
        };
    }
    let path = exe.to_string_lossy().replace('&', "&amp;").replace('<', "&lt;");
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
         <key>Label</key><string>{NAME}</string><key>ProgramArguments</key>\
         <array><string>{path}</string><string>--autostart</string></array>\
         <key>RunAtLoad</key><true/></dict></plist>\n"
    );
    std::fs::write(&file, plist).map_err(|error| format!("write the startup entry: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_stored_yes_is_synchronised() {
        assert!(wanted(Some(true)));
        assert!(!wanted(Some(false)));
        assert!(!wanted(None));
    }

    #[test]
    fn the_entry_starts_the_program_with_the_autostart_flag() {
        let entry = desktop_entry(Path::new("/opt/My Apps/mirrordweller"));
        assert!(entry.contains("Exec=\"/opt/My Apps/mirrordweller\" --autostart\n"));
    }
}
