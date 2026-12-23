//! Putting a verified download in place, the way the Tauri updater did per package kind.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What the caller has to do once the install returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installed {
    /// The new version starts with the next launch.
    Restart,
    /// The installer is running and needs this process gone.
    Quit,
}

pub fn install(target: &str, artifact: &Path) -> Result<Installed, String> {
    if target.starts_with("linux-") && target.contains("-appimage-") {
        let image = std::env::var_os("APPIMAGE")
            .ok_or("This copy is not running from an AppImage, so it cannot replace itself.")?;
        replace_appimage(artifact, Path::new(&image))?;
        Ok(Installed::Restart)
    } else if target.contains("-deb-") {
        package(artifact, "deb", ["dpkg", "-i"])
    } else if target.contains("-rpm-") {
        package(artifact, "rpm", ["rpm", "-U"])
    } else if target.starts_with("windows-") {
        windows(artifact)
    } else if target.starts_with("macos-") {
        macos(artifact)
    } else {
        Err(format!("Updates are not installable for {target}."))
    }
}

/// Swaps the image by renaming, so a failure leaves the old one in place.
fn replace_appimage(artifact: &Path, image: &Path) -> Result<(), String> {
    let mut staged = image.as_os_str().to_os_string();
    staged.push(".update");
    let staged = PathBuf::from(staged);
    let result = std::fs::copy(artifact, &staged)
        .and_then(|_| executable(&staged))
        .and_then(|()| std::fs::rename(&staged, image));
    if result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    result.map_err(|error| format!("Failed to replace the AppImage: {error}"))
}

#[cfg(unix)]
fn executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// The package tools want their own extension on the file.
fn named(artifact: &Path, extension: &str) -> Result<PathBuf, String> {
    let named = artifact.with_extension(extension);
    std::fs::copy(artifact, &named).map_err(|error| format!("Failed to stage update: {error}"))?;
    Ok(named)
}

fn package(artifact: &Path, extension: &str, tool: [&str; 2]) -> Result<Installed, String> {
    let file = named(artifact, extension)?;
    let status = Command::new("pkexec").args(tool).arg(&file).status();
    let _ = std::fs::remove_file(&file);
    match status {
        Ok(status) if status.success() => Ok(Installed::Restart),
        Ok(status) => Err(format!("Installing the package failed ({status}).")),
        Err(error) => Err(format!("pkexec could not be started: {error}")),
    }
}

/// The NSIS installer, passive, updating in place and starting the app again.
fn windows(artifact: &Path) -> Result<Installed, String> {
    let installer = named(artifact, "exe")?;
    Command::new(installer)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()
        .map_err(|error| format!("The installer could not be started: {error}"))?;
    Ok(Installed::Quit)
}

/// Unpacks the bundle beside nothing, then trades places with the running one.
fn macos(artifact: &Path) -> Result<Installed, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let bundle = exe
        .ancestors()
        .find(|path| path.extension().is_some_and(|ext| ext == "app"))
        .ok_or("This copy is not inside an application bundle, so it cannot replace itself.")?;
    let staging = artifact.with_extension("unpacked");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
    let result = unpack(artifact, &staging).and_then(|new| swap(&new, bundle, &staging));
    let _ = std::fs::remove_dir_all(&staging);
    result.map(|()| Installed::Restart)
}

fn unpack(archive: &Path, into: &Path) -> Result<PathBuf, String> {
    let status = Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .status()
        .map_err(|error| format!("tar: {error}"))?;
    if !status.success() {
        return Err(format!("Unpacking the update failed ({status})."));
    }
    std::fs::read_dir(into)
        .map_err(|error| error.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "app"))
        .ok_or_else(|| "The update holds no application bundle.".into())
}

fn swap(new: &Path, bundle: &Path, staging: &Path) -> Result<(), String> {
    let old = staging.join("previous");
    let moved = std::fs::rename(bundle, &old).and_then(|()| {
        std::fs::rename(new, bundle).inspect_err(|_| {
            let _ = std::fs::rename(&old, bundle);
        })
    });
    match moved {
        Ok(()) => Ok(()),
        Err(_) => swap_as_admin(new, bundle),
    }
}

/// `/Applications` can need an administrator; the paths travel as arguments, never
/// as script text.
fn swap_as_admin(new: &Path, bundle: &Path) -> Result<(), String> {
    const SCRIPT: &str = "on run argv
do shell script \"rm -rf \" & quoted form of item 2 of argv & \" && mv -f \" & quoted form of item 1 of argv & \" \" & quoted form of item 2 of argv with administrator privileges
end run";
    let status = Command::new("/usr/bin/osascript")
        .args(["-e", SCRIPT])
        .args([new, bundle])
        .status()
        .map_err(|error| format!("osascript: {error}"))?;
    match status.success() {
        true => Ok(()),
        false => Err("Replacing the application was not permitted.".into()),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn an_appimage_is_replaced_whole_and_executable() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (new, image) = (dir.path().join("new"), dir.path().join("App.AppImage"));
        std::fs::write(&new, b"new").unwrap();
        std::fs::write(&image, b"old").unwrap();

        replace_appimage(&new, &image).unwrap();

        assert_eq!(std::fs::read(&image).unwrap(), b"new");
        let mode = std::fs::metadata(&image).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}
