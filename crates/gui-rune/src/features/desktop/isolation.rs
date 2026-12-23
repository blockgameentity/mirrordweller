//! Game isolation from the tray: off at once, on only after saying what it changes.

use rune::Tx;

use super::mode;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

pub fn toggle(s: &mut State, tx: &mut Tx) {
    let Some(host) = s.backend.host() else {
        return;
    };
    if host.game_isolation_snapshot().enabled {
        set(s, false);
        return;
    }
    mode::show(s, tx);
    let mut detail = vec![i18n::display("game_isolation.summary")];
    for key in ["effect_game_log", "effect_presence", "effect_vr", "effect_automation"] {
        detail.push(format!("• {}", i18n::display(&format!("game_isolation.{key}"))));
    }
    detail.push(i18n::display("game_isolation.unchanged"));
    s.ui.confirm = Some(Confirm::new(
        i18n::display("game_isolation.confirm_title"),
        detail.join("\n"),
        i18n::display("game_isolation.confirm"),
        |s: &mut State, _tx| set(s, true),
    ));
}

fn set(s: &State, on: bool) {
    s.backend.send("app__game_isolation_set", move |host| async move {
        host.set_game_isolation_enabled(on)
    });
}
