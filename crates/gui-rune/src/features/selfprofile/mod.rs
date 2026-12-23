//! The signed-in user: the status dialog and the profile editor.
//!
//! Both dialogs open by name (`s.ui.open`) and load when they first appear.

use rune::{El, Tx};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::state::State;

mod account;
mod badges;
mod decor;
mod demo;
mod details;
mod editor;
mod entry;
mod host;
mod model;
mod pictures;
mod presets;
mod settings;
mod state;
mod status;
#[cfg(test)]
mod tests;
mod widgets;

pub use demo::{demo, demo_dialog};
pub use entry::{StandingWarning, open_account, standing_warning};
pub use state::Slice;

pub static FEATURE: Feature = Feature {
    overlays,
    on_event,
    ..Feature::named("selfprofile")
};

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if !s.signed_in {
        return;
    }
    if s.ui.is_open(status::NAME) {
        status::build(s, k, layer);
    } else if s.ui.is_open(editor::NAME) {
        editor::build(s, k, layer);
    }
}

/// Another account must not inherit this one's drafts or late answers.
fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    if event.name != "authenticatedSessionProjection" {
        return;
    }
    let me = s.store.me();
    if s.features.selfprofile.account != me {
        let me = me.to_owned();
        let generation = s.features.selfprofile.generation + 1;
        s.features.selfprofile = Slice { account: me, generation, ..Slice::default() };
        if s.ui.is_open(status::NAME) || s.ui.is_open(editor::NAME) {
            s.ui.open = None;
        }
    }
}
