//! The current background picture when it is a file on this computer.

use std::fmt;
use std::sync::Arc;

use rune::{Image, ImageCache};

use crate::state::State;

#[derive(Clone)]
pub struct Local {
    pub path: String,
    pub image: Image,
}

impl fmt::Debug for Local {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Local").field("path", &self.path).finish()
    }
}

/// Decodes the snapshot's file once, off the UI thread.
pub fn load(s: &mut State) {
    let path = s
        .features
        .themes
        .background
        .as_ref()
        .and_then(|b| b.snapshot.as_ref())
        .and_then(|snapshot| snapshot.image_path.clone())
        .filter(|path| !path.is_empty());
    let Some(path) = path else { return };
    if s.features.themes.picture.as_ref().is_some_and(|p| p.path == path) {
        return;
    }
    s.backend.blocking(
        "themes__background_preview",
        move |host| {
            let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
            let app = host.app().clone();
            let cache = ImageCache::new(Arc::new(move || app.update(|_s, _tx| {})));
            let image = cache.load_scaled(bytes, 512.0, 2.0);
            Ok::<_, String>(Local { path, image })
        },
        |s, result, _tx| match result {
            Ok(local) => s.features.themes.picture = Some(local),
            Err(error) => tracing::warn!(%error, "background preview"),
        },
    );
}
