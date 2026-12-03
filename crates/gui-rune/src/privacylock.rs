//! The privacy lock, ported from `src/features/privacy-lock/`.
//!
//! A six-digit code locks the app: the overlay covers a locked window, the
//! dialog sets, changes or clears the code, and recovery goes through the
//! account password or a QR device login. `privacyLockOutcomeMessage` maps every
//! backend outcome to the message the panels show.

use rune::tok::{radius, space, type_};
use rune::{El, TextEdit, col, el, row, text, text_input};
use rune::TextStyle;

use crate::theme::Palette;

/// `LOCK_CODE_LENGTH`: the code is always this many digits.
pub const LOCK_CODE_LENGTH: usize = 6;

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

    /// The phase's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Pending => "pending",
            Self::Locked => "locked",
        }
    }

    /// Parses a stored phase, defaulting to `off`.
    #[must_use]
    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "pending" => Self::Pending,
            "locked" => Self::Locked,
            _ => Self::Off,
        }
    }
}

/// `PrivacyLockOutcome`: what the backend answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    WrongPassword,
    AccountPasswordUnavailable,
    PasswordNotSet,
    PasswordAlreadySet,
    NoActiveSession,
    AccountMismatch,
    DeviceCodeExpired,
    DeviceDenied,
    DeviceFailed(String),
    Cancelled,
}

impl Outcome {
    /// `privacyLockOutcomeMessage`: the message key, or `None` on success.
    ///
    /// A `deviceFailed` outcome carries the backend's own reason when it has
    /// one, so an empty reason falls back to the generic key.
    #[must_use]
    pub fn message_key(&self) -> Option<&str> {
        Some(match self {
            Self::Ok => return None,
            Self::WrongPassword => "privacy_lock.error.wrong_password",
            Self::AccountPasswordUnavailable => "privacy_lock.error.account_password_unavailable",
            Self::PasswordNotSet => "privacy_lock.error.password_not_set",
            Self::PasswordAlreadySet => "privacy_lock.error.password_already_set",
            Self::NoActiveSession => "privacy_lock.error.no_session",
            Self::AccountMismatch => "privacy_lock.error.account_mismatch",
            Self::DeviceCodeExpired => "device_login.expired_title",
            Self::DeviceDenied => "device_login.denied",
            Self::DeviceFailed(reason) => {
                if reason.trim().is_empty() {
                    "device_login.failed_title"
                } else {
                    return Some(reason.as_str());
                }
            }
            Self::Cancelled => "privacy_lock.error.verification_cancelled",
        })
    }

    /// The reason a `deviceFailed` outcome carries, if it has one.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::DeviceFailed(reason) if !reason.trim().is_empty() => Some(reason.trim()),
            _ => None,
        }
    }

    /// Whether the code was accepted.
    #[must_use]
    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok)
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

impl View {
    /// The title, description and submit keys, as `VIEW_COPY` holds them.
    #[must_use]
    pub fn copy(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Create => (
                "privacy_lock.setup.create_title",
                "privacy_lock.setup.create_description",
                "privacy_lock.action.set",
            ),
            Self::Change => (
                "privacy_lock.setup.change_title",
                "privacy_lock.setup.change_description",
                "privacy_lock.action.change",
            ),
            Self::Clear => (
                "privacy_lock.setup.clear_title",
                "privacy_lock.setup.clear_description",
                "privacy_lock.action.clear",
            ),
        }
    }

    /// The view's stable key.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Change => "change",
            Self::Clear => "clear",
        }
    }
}

/// The view the dialog opens on: a stored code means `change`, none `create`.
#[must_use]
pub fn default_view(has_password: bool) -> View {
    if has_password {
        View::Change
    } else {
        View::Create
    }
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

impl Errors {
    /// Whether the form may be submitted.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.current.is_none()
            && self.next.is_none()
            && self.confirm.is_none()
            && self.account.is_none()
            && self.form.is_none()
    }
}

/// The dialog's fields, all six-digit codes except the account password.
#[derive(Clone)]
pub struct Form {
    pub current: TextEdit,
    pub next: TextEdit,
    pub confirm: TextEdit,
    pub account: TextEdit,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            current: TextEdit::default(),
            next: TextEdit::default(),
            confirm: TextEdit::default(),
            account: TextEdit::default(),
        }
    }
}

impl std::fmt::Debug for Form {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Form").finish_non_exhaustive()
    }
}

impl Form {
    /// `resetForm`: every field cleared.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// `validateNewPassword`: a full code, a matching confirmation, and — when
/// changing — the current code.
#[must_use]
pub fn validate_new_password(form: &Form, view: View) -> Errors {
    let mut errors = Errors::default();
    if form.next.text.chars().count() != LOCK_CODE_LENGTH {
        errors.next = Some("privacy_lock.error.incomplete".to_owned());
    }
    if form.confirm.text != form.next.text {
        errors.confirm = Some("privacy_lock.error.mismatch".to_owned());
    }
    if view == View::Change && form.current.text.chars().count() != LOCK_CODE_LENGTH {
        errors.current = Some("privacy_lock.error.current_required".to_owned());
    }
    errors
}

#[path = "privacylock_split.rs"]
mod split;
pub use split::*;
