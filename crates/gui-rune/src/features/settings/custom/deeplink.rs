//! Whether `vrcx-0://` links open this app, and making them do so. macOS is
//! asked through `osascript`, because this crate allows no `unsafe` calls.

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use std::process::Command;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
const SCHEME: &str = "vrcx-0";
#[cfg(target_os = "macos")]
const BUNDLE: &str = "com.vrcx-0.app";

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
        let mut query = super::super::autostart::reg();
        let output = query.args(["query", &key, "/ve"]).output().ok()?;
        let exe = std::env::current_exe().ok()?;
        let value = String::from_utf8_lossy(&output.stdout).to_lowercase();
        Some(value.contains(&exe.to_string_lossy().to_lowercase()))
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "ObjC.import('CoreServices'); \
             const h = $.LSCopyDefaultHandlerForURLScheme($('{SCHEME}')); \
             h ? ObjC.unwrap(ObjC.castRefToObject(h)) : ''"
        );
        Some(javascript(&script).ok()? == BUNDLE)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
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
        run(Command::new("xdg-mime"), &["default", &file, &format!("x-scheme-handler/{SCHEME}")])
    }
    #[cfg(target_os = "windows")]
    {
        use super::super::autostart::reg;
        let key = format!(r"HKCU\Software\Classes\{SCHEME}");
        run(reg(), &["add", &key, "/ve", "/d", "URL:Mirrordweller", "/f"])?;
        run(reg(), &["add", &key, "/v", "URL Protocol", "/d", "", "/f"])?;
        let command = format!(r"{key}\shell\open\command");
        run(reg(), &["add", &command, "/ve", "/d", &format!("\"{exe}\" \"%1\""), "/f"])
    }
    #[cfg(target_os = "macos")]
    {
        let _ = exe;
        let script = format!(
            "ObjC.import('CoreServices'); \
             $.LSSetDefaultHandlerForURLScheme($('{SCHEME}'), $('{BUNDLE}'))"
        );
        match javascript(&script)?.as_str() {
            "0" => Ok(()),
            status => Err(format!(
                "macOS failed to register the vrcx-0:// link handler: OSStatus {status}"
            )),
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = exe;
        Err("not supported on this system".to_owned())
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn run(mut command: Command, args: &[&str]) -> Result<(), String> {
    let status = command.args(args).status().map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        let program = command.get_program().to_string_lossy();
        Err(format!("{program} failed with {status}"))
    }
}

#[cfg(target_os = "linux")]
fn desktop_entry(exe: &str) -> String {
    let quoted = exe.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "[Desktop Entry]\nType=Application\nName=Mirrordweller\nExec=\"{quoted}\" %u\n\
         Terminal=false\nNoDisplay=true\nMimeType=x-scheme-handler/{SCHEME};\n"
    )
}

/// Runs a line of JavaScript for Automation and returns what it answers.
#[cfg(target_os = "macos")]
fn javascript(script: &str) -> Result<String, String> {
    let output = Command::new("osascript")
        .args(["-l", "JavaScript", "-e", script])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
