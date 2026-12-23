//! What waits for the database. The app hands over its startup, and the upgrade
//! check decides when it runs.

use rune::Tx;

use super::startup;
use crate::state::State;

/// The app's startup. `true` when the database can be used; `false` when it
/// cannot, so only what is needed to show that may run.
pub type Boot = fn(&mut State, &mut Tx, bool);

#[derive(Debug, Clone, Default)]
pub(super) struct Gate {
    /// Nothing that writes may run.
    held: bool,
    boot: Option<Boot>,
    told_unusable: bool,
}

/// Runs `boot` once the database is current or has been upgraded.
pub fn after_database(s: &mut State, boot: Boot) {
    s.features.maintenance.gate = Gate {
        held: true,
        boot: Some(boot),
        told_unusable: false,
    };
    super::database::check(s);
}

/// Whether the database is still being checked, upgraded or repaired.
#[must_use]
pub fn database_held(s: &State) -> bool {
    s.features.maintenance.gate.held
}

pub(super) fn usable(s: &mut State, tx: &mut Tx) {
    let gate = &mut s.features.maintenance.gate;
    gate.held = false;
    if let Some(boot) = gate.boot.take() {
        boot(s, tx, true);
        startup::run(s);
    }
}

/// The database stays held; a later retry may still release it.
pub(super) fn unusable(s: &mut State, tx: &mut Tx) {
    let gate = &mut s.features.maintenance.gate;
    if gate.told_unusable {
        return;
    }
    if let Some(boot) = gate.boot {
        gate.told_unusable = true;
        boot(s, tx, false);
    }
}
