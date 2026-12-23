//! The features. Each one owns a module here and nothing outside it.
//!
//! A feature keeps its data in its own `Slice` (`s.features.<name>`), draws its
//! routes, loads when one of them opens and listens to the runtime's events. It
//! plugs in through one [`Feature`] value, so adding to it touches no shared
//! file.

use rune::{El, Tx};
use rune_kit::Kit;

use crate::backend::events::Event;
use crate::state::{Route, State};

macro_rules! features {
    ($($name:ident),* $(,)?) => {
        $(pub mod $name;)*

        /// Every feature's own state.
        #[derive(Debug, Clone, Default)]
        pub struct Slices {
            $(pub $name: $name::Slice,)*
        }

        /// Every feature, in the order they hear events and draw overlays.
        pub static FEATURES: &[&Feature] = &[$(&$name::FEATURE),*];
    };
}

features! {
    login, now, dashboard, feed, sessions, activity, people, mutual, favorites,
    worlds, groups, avatars, media, gallery, tools, tooldialogs, settings,
    maintenance, themes, inbox, assistant, profile, selfprofile, worldview,
    groupview, avatarview, invites, command, desktop, lock,
}

/// How a feature plugs into the window. Unset hooks do nothing.
pub struct Feature {
    pub name: &'static str,
    /// Draws `route`, or `None` when it belongs to another feature.
    pub page: fn(&State, &Kit, &mut Vec<El>, Route) -> Option<El>,
    /// Buttons beside the page title.
    pub actions: fn(&State, &Kit, &mut Vec<El>, Route) -> Vec<El>,
    /// Draws the person, world, group or avatar `s.dialog` holds. `wide` is the
    /// full page rather than the side dock.
    pub detail: fn(&State, &Kit, &mut Vec<El>, bool) -> Option<El>,
    /// Pushes the feature's dialogs and menus.
    pub overlays: fn(&State, &Kit, &mut Vec<El>),
    /// A route became visible: load what it needs. Only act on your own routes.
    pub opened: fn(&mut State, Route, &mut Tx),
    /// `s.dialog` now shows another entity: load it. Only act on your own kind.
    pub inspected: fn(&mut State, &mut Tx),
    /// The runtime said something; the shared store already knows it.
    pub on_event: fn(&mut State, &Event, &mut Tx),
}

impl Feature {
    /// A feature with no hooks, to update with `..Feature::named("x")`.
    #[must_use]
    pub const fn named(name: &'static str) -> Self {
        Self {
            name,
            page: |_, _, _, _| None,
            actions: |_, _, _, _| Vec::new(),
            detail: |_, _, _, _| None,
            overlays: |_, _, _| {},
            opened: |_, _, _| {},
            inspected: |_, _| {},
            on_event: |_, _, _| {},
        }
    }
}

/// Hands an event to the store, then to every feature.
pub fn dispatch(s: &mut State, event: &Event, tx: &mut Tx) {
    let was_signed_in = s.signed_in;
    crate::store::on_event(s, event, tx);
    for feature in FEATURES {
        (feature.on_event)(s, event, tx);
    }
    crate::shell::on_event(s, event, tx);
    if s.signed_in && !was_signed_in {
        settings::hydrate(s);
        let route = s.landing_route();
        crate::shell::go(s, route, tx);
    }
}

/// Whether `route`'s page is being drawn: it is the current route, or a panel of
/// the dashboard on screen holds it. Live updates check this, not the route.
#[must_use]
pub fn route_on_screen(s: &State, route: Route) -> bool {
    s.visible_route() == route || dashboard::embeds(s, route)
}
