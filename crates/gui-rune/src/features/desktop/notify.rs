//! Desktop notifications through what each system ships: `notify-send` on Linux,
//! `osascript` on macOS and a PowerShell toast on Windows. Text is only ever passed as
//! an argument or in the environment, never as part of a script.

use std::cell::RefCell;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use vrcx_0_runtime_host_desktop::notification::{DesktopNotificationAction, DesktopNotifier};

use super::mode;
use crate::backend::Host;

thread_local! {
    /// The last sign-in warning, so that a burst of failures says it once.
    static LAST_AUTH: RefCell<Option<(String, Instant)>> = const { RefCell::new(None) };
}

pub fn background_started(host: &Host) {
    own(mode::background_started_labels(&mode::language(host)));
}

/// Says that signing in failed, at most once per reason every five seconds.
pub fn auth_failure(host: &Host, reason: &str) {
    let repeated = LAST_AUTH.with_borrow(|last| {
        last.as_ref()
            .is_some_and(|(key, at)| key == reason && at.elapsed() < Duration::from_secs(5))
    });
    if !repeated {
        LAST_AUTH.set(Some((reason.to_string(), Instant::now())));
        own(mode::auth_failure_labels(&mode::language(host)));
    }
}

fn own((title, body): (String, String)) {
    if let Err(error) = Notifier.show(&title, Some(&body), None, false, None) {
        tracing::warn!(%error, "failed to show a notification");
    }
}

pub struct Notifier;

impl DesktopNotifier for Notifier {
    fn show(
        &self,
        title: &str,
        body: Option<&str>,
        image: Option<&str>,
        play_sound: bool,
        _action: Option<&DesktopNotificationAction>,
    ) -> Result<(), String> {
        let image = image.filter(|path| !path.trim().is_empty());
        raise(title, body.unwrap_or_default(), image, play_sound)
    }
}

/// Phones show it with the app's own icon and the sound the user chose for the app.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn raise(title: &str, body: &str, _image: Option<&str>, _sound: bool) -> Result<(), String> {
    if vrcx_0_platform::mobile::notify(title, body) {
        Ok(())
    } else {
        Err("notifications are not allowed on this device".into())
    }
}

/// Starts the notification helper without waiting for it.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn raise(title: &str, body: &str, image: Option<&str>, sound: bool) -> Result<(), String> {
    let mut child = command(title, body, image, sound)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("notification: {error}"))?;
    // Reaped elsewhere: the caller must not wait for the notification server.
    std::thread::spawn(move || {
        if !child.wait().is_ok_and(|status| status.success()) {
            tracing::warn!("the notification helper failed");
        }
    });
    Ok(())
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
fn command(title: &str, body: &str, image: Option<&str>, sound: bool) -> Command {
    let mut command = Command::new("notify-send");
    command.args(["--app-name", crate::TITLE]);
    if let Some(image) = image {
        command.arg("--icon").arg(image);
    }
    if sound {
        command.arg("--hint=string:sound-name:message-new-instant");
    }
    // Servers read the body as markup.
    let body = body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    command.arg("--").arg(title).arg(body);
    command
}

#[cfg(target_os = "macos")]
fn command(title: &str, body: &str, _image: Option<&str>, sound: bool) -> Command {
    let sound = if sound { " sound name \"default\"" } else { "" };
    let script = format!(
        "on run argv\ndisplay notification (item 2 of argv) with title (item 1 of argv){sound}\nend run"
    );
    let mut command = Command::new("/usr/bin/osascript");
    command.args(["-e", &script]).args([title, body]);
    command
}

#[cfg(windows)]
fn command(title: &str, body: &str, image: Option<&str>, sound: bool) -> Command {
    use std::os::windows::process::CommandExt;

    const SCRIPT: &str = r#"
$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$kind = if ($env:VRCX_IMAGE) { 'ToastImageAndText02' } else { 'ToastText02' }
$xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent($kind)
$text = $xml.GetElementsByTagName('text')
$null = $text.Item(0).AppendChild($xml.CreateTextNode($env:VRCX_TITLE))
$null = $text.Item(1).AppendChild($xml.CreateTextNode($env:VRCX_BODY))
if ($env:VRCX_IMAGE) { $xml.GetElementsByTagName('image').Item(0).SetAttribute('src', $env:VRCX_IMAGE) }
if (-not $env:VRCX_SOUND) {
    $audio = $xml.CreateElement('audio'); $audio.SetAttribute('silent', 'true')
    $null = $xml.DocumentElement.AppendChild($audio)
}
$toast = [Windows.UI.Notifications.ToastNotification]::new($xml)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($env:VRCX_APP_ID).Show($toast)
"#;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let mut command = Command::new(format!(
        "{root}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"
    ));
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env("VRCX_TITLE", title)
        .env("VRCX_BODY", body)
        .env("VRCX_IMAGE", image.unwrap_or_default())
        .env("VRCX_SOUND", if sound { "1" } else { "" })
        .env("VRCX_APP_ID", super::APP_ID)
        .creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(all(test, unix, not(target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn text_stays_argument_data() {
        let command = command("-u", "<b>&", None, true);
        let args: Vec<_> = command.get_args().filter_map(|arg| arg.to_str()).collect();
        assert_eq!(args[args.len() - 3..], ["--", "-u", "&lt;b&gt;&amp;"]);
    }
}
