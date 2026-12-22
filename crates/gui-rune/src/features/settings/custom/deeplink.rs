//! Whether `vrcx-0://` links open this app, and making them do so. macOS
//! takes this from the app bundle, so there is nothing to show there.

use std::process::Command;

const SCHEME: &str = "vrcx-0";

/// `None` where the registration cannot be read or changed.
pub fn status() -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        let output = Command::new("xdg-mime")
            .args(["query", "default", &format!("x-scheme-handler/{SCHEME}")])
            .output()
            .ok()?;
        let handler = String::from_utf8_lossy(&output.stdout);
        Some(!handler.trim().is_empty() && handler.to_lowercase().contains(SCHEME))
    }
    #[cfg(target_os = "windows")]
    {
        let key = format!(r"HKCU\Software\Classes\{SCHEME}\shell\open\command");
        let output = Command::new("reg").args(["query", &key, "/ve"]).output().ok()?;
        let exe = std::env::current_exe().ok()?;
        let value = String::from_utf8_lossy(&output.stdout).to_lowercase();
        Some(value.contains(&exe.to_string_lossy().to_lowercase()))
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        None
    }
}

/// Registers this executable for the scheme.
pub fn repair() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let exe = exe.to_string_lossy();
    #[cfg(target_os = "linux")]
    {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|home| std::path::PathBuf::from(home).join(".local/share"))
            })
            .ok_or("no home directory")?;
        let folder = data.join("applications");
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let file = format!("{SCHEME}-url-handler.desktop");
        std::fs::write(folder.join(&file), desktop_entry(&exe))
            .map_err(|error| error.to_string())?;
        run("xdg-mime", &["default", &file, &format!("x-scheme-handler/{SCHEME}")])
    }
    #[cfg(target_os = "windows")]
    {
        let key = format!(r"HKCU\Software\Classes\{SCHEME}");
        run("reg", &["add", &key, "/ve", "/d", "URL:VRCX-0", "/f"])?;
        run("reg", &["add", &key, "/v", "URL Protocol", "/d", "", "/f"])?;
        let command = format!(r"{key}\shell\open\command");
        run("reg", &["add", &command, "/ve", "/d", &format!("\"{exe}\" \"%1\""), "/f"])
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = exe;
        Err("not supported on this system".to_owned())
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program).args(args).status().map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} failed with {status}"))
    }
}

#[cfg(target_os = "linux")]
fn desktop_entry(exe: &str) -> String {
    let quoted = exe.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "[Desktop Entry]\nType=Application\nName=VRCX-0\nExec=\"{quoted}\" %u\n\
         Terminal=false\nNoDisplay=true\nMimeType=x-scheme-handler/{SCHEME};\n"
    )
}
