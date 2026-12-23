//! The privacy lock, ported from `src/features/privacy-lock/`.
//!
//! A six-digit code locks the app: the overlay covers a locked window, the
//! dialog sets, changes or clears the code, and recovery goes through the
//! account password or a QR device login. `privacyLockOutcomeMessage` maps every
//! backend outcome to the message the panels show.

use rune::TextEdit;

/// `PrivacyLockPhase`, as the overlay reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// No lock configured.
    #[default]
    Off,
    /// The lock is engaged and the code is being checked.
    Pending,
    /// The window is covered until the code is accepted.
    Locked,
}

impl Phase {
    /// `covering`: the overlay is shown for `pending` and `locked`.
    #[must_use]
    pub fn covering(self) -> bool {
        matches!(self, Self::Pending | Self::Locked)
    }

}

/// `DialogView`: which form the dialog shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Setting a code where none existed.
    Create,
    /// Changing a code that exists.
    Change,
    /// Clearing the code.
    Clear,
}

/// The errors `validateNewPassword` reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Errors {
    pub current: Option<String>,
    pub next: Option<String>,
    pub confirm: Option<String>,
    pub account: Option<String>,
    pub form: Option<String>,
}

/// The dialog's fields, all six-digit codes except the account password.
#[derive(Clone)]
#[derive(Default)]
pub struct Form {
    pub current: TextEdit,
    pub next: TextEdit,
    pub confirm: TextEdit,
    pub account: TextEdit,
}


impl std::fmt::Debug for Form {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Form").finish_non_exhaustive()
    }
}

#[path = "privacylock_split.rs"]
mod split;
pub use split::*;
