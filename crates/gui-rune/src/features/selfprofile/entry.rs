//! What the friends dock's own menu asks of this feature.

use rune::{Icon, Tx};

use super::state::Tab;
use super::{editor, host, model};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

/// Opens the profile editor on the Account tab.
pub fn open_account(s: &mut State, _tx: &mut Tx) {
    if s.ui.is_open(editor::NAME) {
        editor::show(s, Tab::Account);
    } else {
        // The editor takes this up when it appears.
        s.features.selfprofile.wanted = Some(Tab::Account);
        s.ui.open = Some(editor::NAME.to_owned());
    }
}

/// The "VRChat Account" menu entry while the account is not in good standing.
/// Draw the icon in the warning colour.
#[derive(Debug, Clone)]
pub struct StandingWarning {
    pub label: String,
    pub icon: &'static Icon,
}

/// `None` while the account is in good standing, or VRChat has not said.
#[must_use]
pub fn standing_warning(s: &State) -> Option<StandingWarning> {
    let user = host::me(s);
    match model::text(&user, "accountStanding") {
        "" | "good" => None,
        _ => Some(StandingWarning {
            label: i18n::display("dialog.user.actions.vrchat_account"),
            icon: &icons::SHIELD_ALERT,
        }),
    }
}
