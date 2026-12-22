//! The privacy lock (`src/features/privacy-lock/`): the cover over a locked
//! window, and the dialog that sets, changes and removes the lock password.
//!
//! The host owns the lock and persists it, so a window locked when the app quit
//! is locked again at the next start. `s.privacy_lock.phase` is its mirror,
//! which the shell reads to keep everything else off the screen.

mod actions;
mod code;
mod dialog;
mod overlay;
mod recovery;
#[cfg(test)]
mod tests;

use std::fmt;

use rune::{TextEdit, Tx};
use serde::Deserialize;

use super::Feature;
use crate::backend::events::Event;
use crate::privacylock::Phase;
use crate::state::State;

pub use actions::{open_dialog, request};

/// The lock password is always this many digits.
pub const CODE_LENGTH: usize = 4;

/// The dialog name other features may put in `s.ui.open`.
pub const DIALOG: &str = "privacy-lock";

/// What the host says about the lock (`PrivacyLockSnapshot`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    pub revision: u64,
    pub user_id: String,
    pub locked: bool,
    pub has_password: bool,
}

/// Which form the dialog shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Create,
    Change,
    Clear,
}

/// How a forgotten password is replaced by proof of who is asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Password,
    Qr,
}

/// The device-code approval that can remove the lock.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Qr {
    #[default]
    Idle,
    Starting,
    Waiting {
        url: String,
        expires_at: i64,
    },
    Expired,
    Failed,
}

/// Messages under the dialog's fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Errors {
    pub current: Option<String>,
    pub next: Option<String>,
    pub confirm: Option<String>,
    pub account: Option<String>,
    pub form: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Open {
    /// `None` follows whether a password exists.
    pub view: Option<View>,
    /// Lock as soon as the first password is set.
    pub engage_after: bool,
}

/// What this feature remembers. Typed secrets never reach `Debug`.
#[derive(Clone, Default)]
pub struct Slice {
    pub snapshot: Snapshot,
    /// The lock screen's four digits.
    pub unlock: TextEdit,
    pub unlock_error: Option<String>,
    /// The lock screen shows recovery instead of the digits.
    pub recovering: bool,
    pub dialog: Option<Open>,
    pub current: TextEdit,
    pub next: TextEdit,
    pub confirm: TextEdit,
    /// The VRChat account password, for removing the lock.
    pub account: TextEdit,
    pub errors: Errors,
    /// The recovery method picked, on the lock screen or in the dialog.
    pub method: Option<Method>,
    pub submitting: bool,
    pub qr: Qr,
    pub qr_error: Option<String>,
    /// Bumped to drop the answers of an abandoned QR round.
    qr_round: u64,
    signing_out: bool,
}

impl fmt::Debug for Slice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Slice")
            .field("snapshot", &self.snapshot)
            .field("submitting", &self.submitting)
            .finish_non_exhaustive()
    }
}

impl Slice {
    /// Forgets everything typed.
    fn clear_fields(&mut self) {
        for field in [
            &mut self.unlock,
            &mut self.current,
            &mut self.next,
            &mut self.confirm,
            &mut self.account,
        ] {
            field.clear();
        }
        self.errors = Errors::default();
        self.unlock_error = None;
    }
}

pub static FEATURE: Feature = Feature {
    overlays: overlay::build,
    on_event,
    ..Feature::named("lock")
};

fn on_event(s: &mut State, event: &Event, _tx: &mut Tx) {
    if event.name == "privacyLockState" {
        if let Some(snapshot) = event.decode::<Snapshot>() {
            actions::apply(s, snapshot);
        }
    }
    actions::sync(s);
}

/// The phase for the signed-in account `me` (`resolvePrivacyLockPhase`).
/// `Off` covers both "nobody signed in" and "unlocked".
fn phase(me: &str, snapshot: &Snapshot) -> Phase {
    if me.is_empty() {
        Phase::Off
    } else if snapshot.user_id != me {
        Phase::Pending
    } else if snapshot.locked {
        Phase::Locked
    } else {
        Phase::Off
    }
}
