//! What someone is to me: a gold filled star for a favourite, a heart for a
//! friend. The same mark on every list.

use rune::{Color, El, Icon, Tx, icon, oklch};
use rune_kit::{IconButton, IconButtonVariant, Kit};

use super::icons;
use crate::i18n;
use crate::state::State;

/// A favourite's star. The warning colour is brown on a light page.
pub fn gold(k: &Kit) -> Color {
    if k.dark { k.c.warning.icon } else { oklch(0.68, 0.15, 75.0) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Affinity {
    Favorite,
    Friend,
}

impl Affinity {
    /// A favourite is a friend too: the star says both.
    pub fn new(favorite: bool, friend: bool) -> Option<Self> {
        if favorite {
            Some(Self::Favorite)
        } else {
            friend.then_some(Self::Friend)
        }
    }

    pub fn of(s: &State, user_id: &str) -> Option<Self> {
        if user_id.is_empty() {
            return None;
        }
        Self::new(
            s.store.favorites.is_friend_favorite(user_id),
            s.store.roster.friends.contains_key(user_id),
        )
    }

    pub fn look(self, k: &Kit) -> (&'static Icon, Color) {
        match self {
            Self::Favorite => (&icons::STAR_FILLED, gold(k)),
            Self::Friend => (&icons::HEART, k.c.icon_accent),
        }
    }

    pub fn label(self) -> String {
        i18n::display(match self {
            Self::Favorite => "common.affinity.favorite",
            Self::Friend => "common.affinity.friend",
        })
    }

    pub fn mark(self, k: &Kit, size: f32) -> El {
        let (glyph, color) = self.look(k);
        icon(glyph, size).color(color).label(self.label()).help(self.label())
    }
}

/// The star beside a name whose being a friend goes without saying.
pub fn favorite_mark(k: &Kit, favorite: bool) -> Option<El> {
    favorite.then(|| Affinity::Favorite.mark(k, 12.0))
}

/// Keeps something as a favourite: an outline until it is one, then the gold star.
#[must_use]
pub fn favorite_button(k: &Kit, key: &str, on: bool, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let label = i18n::display("dialog.screenshot_metadata.favorite");
    let star = if on { super::tinted(&icons::STAR_FILLED, gold(k)) } else { IconButton::new(&icons::STAR) };
    star.variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}
