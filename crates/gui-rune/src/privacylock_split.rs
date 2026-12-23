use super::*;

/// The dialog's state.
#[derive(Debug, Clone)]
pub struct LockState {
    pub phase: Phase,
    /// Whether a code is stored.
    pub has_password: bool,
    /// The dialog is open.
    pub open: bool,
    /// The lock engages once a code is set, as the setup request asks.
    pub engage_after_setup: bool,
    /// The view the user picked; `None` follows `has_password`.
    pub view: Option<View>,
    pub form: Form,
    pub errors: Errors,
    /// A request is in flight.
    pub submitting: bool,
    /// Clearing falls back to the account password or a QR login.
    pub clear_with_qr: bool,
    /// The account's password is saved, so the password route is offered.
    pub has_saved_account_password: bool,
}

impl Default for LockState {
    fn default() -> Self {
        Self {
            phase: Phase::Off,
            has_password: false,
            open: false,
            engage_after_setup: false,
            view: None,
            form: Form::default(),
            errors: Errors::default(),
            submitting: false,
            clear_with_qr: false,
            has_saved_account_password: false,
        }
    }
}

#[path = "privacylock_part.rs"]
mod part;
