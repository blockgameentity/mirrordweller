//! "Mark all as read": the unseen notifications and the dots in the sections.

use rune::Tx;

use crate::state::State;

pub(in crate::shell) fn mark_all_read(s: &mut State, _tx: &mut Tx) {
    s.notified_keys.clear();
    crate::features::inbox::mark_all_seen(s);
}
