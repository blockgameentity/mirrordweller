//! When friends got to where they are: seen live, or read from the recorded history.

use super::slice;
use crate::state::State;

/// When `user` got to `location`, if anyone saw them arrive.
pub(crate) fn dwell_since(s: &State, user: &str, location: &str) -> Option<i64> {
    slice::read(s, |sh| since(sh, user, location))
}

/// The same tag, whatever extras either spelling carries.
fn same_room(a: &str, b: &str) -> bool {
    a == b || (a.contains(':') && a.split('~').next() == b.split('~').next())
}

pub(super) fn since(sh: &slice::Shell, user: &str, location: &str) -> Option<i64> {
    let seen = sh.dwell.get(user).filter(|(at, ..)| same_room(at, location)).and_then(|(_, since, _)| *since);
    seen.or_else(|| {
        sh.arrived.get(user).filter(|(at, _)| same_room(at, location)).map(|(_, since)| *since)
    })
}

/// Takes over from the recorded history when friends got where they are.
pub(crate) fn arrived(s: &mut State, found: &[(String, (String, i64))]) {
    slice::edit(s, |sh| sh.arrived.extend(found.iter().cloned()));
}
