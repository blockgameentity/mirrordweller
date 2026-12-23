//! The hooks: opening the page and hearing the runtime.

use rune::Tx;

use super::{background, load, wire};
use crate::backend::events::Event;
use crate::state::{Route, State};

pub fn opened(s: &mut State, route: Route, _tx: &mut Tx) {
    if route != Route::Themes {
        return;
    }
    load::start(s);
    load::catalog(s);
}

pub fn on_event(s: &mut State, event: &Event, tx: &mut Tx) {
    // The look is needed before the page is ever opened.
    if s.signed_in && !s.features.themes.started {
        load::start(s);
    }
    match event.name.as_str() {
        "communityThemeState" => {
            if let Some(projection) = wire::from_event(&event.payload) {
                load::apply_community(s, projection);
            }
        }
        "backgroundImageState" => {
            if let Some(projection) = wire::from_event(&event.payload) {
                background::apply(s, projection, tx);
            }
        }
        _ => {}
    }
}
