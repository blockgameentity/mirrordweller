//! The settings page: every preference, where it is stored and what changing
//! it does. [`hydrate`] also loads the ones other parts of the window read.

mod autostart;
mod behind;
mod change;
mod control;
mod demo;
pub mod custom;
mod hydrate;
mod options;
mod page;
mod prefs;
pub(crate) mod rows;
mod save;
mod beyond;
mod search;
mod text;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use rune::{El, TextEdit, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::state::{Route, State};
use crate::store::Load;

pub use demo::demo;
pub use autostart::sync as sync_autostart;
pub use hydrate::hydrate;
pub use page::open_tab;
pub use beyond::all as beyond;
pub use search::jump;
#[cfg(test)]
pub(crate) use save::save;

/// The host storage key for hardware or software drawing: `"software"` asks
/// for the CPU painter at the next start.
pub const RENDERER_KEY: &str = "VRCX_0_Renderer";

const FIRST_TAB: &str = "system";

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    load: Load,
    pub(crate) prefs: prefs::Prefs,
    facts: hydrate::Facts,
    tab: Option<&'static str>,
    search: TextEdit,
    highlight: Option<String>,
    drafts: HashMap<&'static str, TextEdit>,
    /// The slider being dragged and where it is.
    sliding: Option<(&'static str, f32)>,
    restart_pending: bool,
    pub custom: custom::Data,
}

impl Slice {
    #[must_use]
    pub fn tab(&self) -> &'static str {
        self.tab.unwrap_or(FIRST_TAB)
    }
}

pub static FEATURE: Feature = Feature {
    page: draw,
    overlays,
    opened,
    on_event,
    ..Feature::named("settings")
};

fn draw(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    (route == Route::Settings).then(|| page::build(s, k, layer))
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if s.route == Route::Settings {
        custom::overlays(s, k, layer);
    }
}

fn opened(s: &mut State, route: Route, tx: &mut Tx) {
    if route != Route::Settings {
        return;
    }
    // A dialog left open on the way out does not come back.
    s.features.settings.custom.open = custom::Open::None;
    if s.features.settings.load == Load::Ready {
        let tab = s.features.settings.tab();
        custom::load_tab(s, tab, tx);
    } else {
        hydrate(s);
    }
}

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    custom::api::on_event(s, event);
}
