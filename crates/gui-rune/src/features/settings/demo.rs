//! The page as it looks once loaded, for offline snapshots.

use super::{hydrate, prefs::Prefs, text};
use crate::state::State;
use crate::store::Load;

/// Loads the page with every preference at its default and nothing stored.
pub fn demo(s: &mut State) {
    s.features.settings.prefs = Prefs::default();
    s.features.settings.facts = hydrate::Facts { game_log: true, desktop_widget: true };
    s.features.settings.load = Load::Ready;
    text::sync(s);
}
