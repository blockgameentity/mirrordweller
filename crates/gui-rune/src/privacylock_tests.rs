//! Tests moved out of `privacylock.rs` so both files stay inside the
//! 400-line cap.

use super::*;

#[test]
fn the_phase_covers_only_while_checking_or_locked() {
    assert!(!Phase::Off.covering());
    assert!(Phase::Pending.covering());
    assert!(Phase::Locked.covering());
    assert_eq!(Phase::default(), Phase::Off);
}

