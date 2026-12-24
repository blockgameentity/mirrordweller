//! Phones: the system lets an app read the clipboard only for a paste the user makes.

use vrcx_0_platform::Error;

use super::ClipboardImage;

pub fn get_clipboard_text() -> Result<String, Error> {
    Err(unavailable())
}

pub fn read_clipboard_image() -> Result<Option<ClipboardImage>, Error> {
    Err(unavailable())
}

fn unavailable() -> Error {
    Error::Custom("the clipboard can only be pasted from on this device".into())
}
