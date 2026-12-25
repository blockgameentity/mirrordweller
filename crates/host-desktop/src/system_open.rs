//! Handing a link, file or folder to whatever the system opens it with.

use vrcx_0_platform::Error;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) fn open(target: &str) -> Result<(), Error> {
    open::that(target).map_err(Error::Io)
}

/// A phone app may only send web links out; files and folders stay inside it.
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) fn open(target: &str) -> Result<(), Error> {
    let web = target.starts_with("https://") || target.starts_with("http://");
    if web && vrcx_0_platform::mobile::open_link(target) {
        return Ok(());
    }
    Err(Error::Custom("this cannot be opened on a phone".into()))
}
