//! Signing in: saved accounts, password, two-factor, QR, automatic restore,
//! sign out, account switching and the few settings the sign-in page offers.
//!
//! Ported from `src/features/auth/` and `src/services/auth*`.

mod accounts;
mod auto;
mod cards;
mod data_dialogs;
mod dialogs;
mod foot;
mod page;
mod qr;
mod qr_card;
mod recovery;
mod session;
mod settings;
#[cfg(test)]
mod tests;
mod transfer;

use std::fmt;

use rune::TextEdit;
use vrcx_0_application::auth::{LoginSessionStartInput, SavedAuthSnapshot, TwoFactorMethod};

use super::Feature;
use crate::backend::events::Event;
use crate::state::{Route, State};

pub use accounts::{refresh_accounts, request_sign_out, saved_accounts, sign_out, switch_account};
pub use auto::start;
pub(crate) use qr_card::{remaining, view as qr_view};
pub use recovery::auth_failed;
pub use settings::open_proxy_settings;
pub use transfer::{restart, restart_after_task};

/// What the sign-in is doing right now.
#[derive(Debug, Clone, Default)]
pub enum Step {
    #[default]
    Idle,
    /// Waiting out the automatic sign-in delay.
    Countdown {
        left: u64,
    },
    /// A request is in flight; `account` marks the saved row it came from.
    Signing {
        account: Option<String>,
    },
    Challenge(Box<Challenge>),
}

/// The two-factor question VRChat asked.
#[derive(Clone, Default)]
pub struct Challenge {
    pub attempt_id: String,
    pub mode: TwoFactorMethod,
    pub code: TextEdit,
    pub busy: bool,
    pub error: Option<String>,
}

impl fmt::Debug for Challenge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Challenge")
            .field("mode", &self.mode)
            .field("busy", &self.busy)
            .finish_non_exhaustive()
    }
}

/// How the running sign-in was started.
#[derive(Clone)]
pub enum Flow {
    /// Typed credentials; kept to restart an e-mail challenge.
    Password(LoginSessionStartInput),
    Saved {
        user_id: String,
        name: String,
    },
    Auto {
        user_id: String,
    },
    Device,
}

impl Flow {
    /// The request that begins this flow, or restarts its challenge.
    fn input(&self) -> LoginSessionStartInput {
        match self {
            Self::Password(input) => input.clone(),
            Self::Saved { user_id, .. } | Self::Auto { user_id } => {
                LoginSessionStartInput::SavedCredential {
                    user_id: user_id.clone(),
                }
            }
            Self::Device => LoginSessionStartInput::Device,
        }
    }
}

// The derived form would print the password.
impl fmt::Debug for Flow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Password(_) => "Password",
            Self::Saved { .. } => "Saved",
            Self::Auto { .. } => "Auto",
            Self::Device => "Device",
        })
    }
}

/// The QR card.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum QrView {
    #[default]
    Closed,
    Starting,
    Pending {
        attempt_id: String,
        url: String,
        expires_at: i64,
    },
    Expired,
    Failed(String),
}

/// The password form.
#[derive(Clone)]
pub struct Form {
    pub username: TextEdit,
    pub password: TextEdit,
    pub save: bool,
    pub username_error: Option<String>,
    pub password_error: Option<String>,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            username: TextEdit::default(),
            password: TextEdit::default(),
            save: true,
            username_error: None,
            password_error: None,
        }
    }
}

impl fmt::Debug for Form {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Form")
            .field("save", &self.save)
            .finish_non_exhaustive()
    }
}

/// An account without a saved password, chosen to sign in again.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub user_id: String,
    /// Its session ran out, which the page says.
    pub expired: bool,
}

/// What this feature remembers.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    pub snapshot: Option<SavedAuthSnapshot>,
    pub loading: bool,
    /// The window is open but the settings are not read yet, so the page waits: a
    /// form in the wrong language and size would flash by.
    pub(crate) starting: bool,
    /// Bumped by every new sign-in action, so older answers are dropped.
    attempt: u64,
    pub step: Step,
    pub flow: Option<Flow>,
    pub qr: QrView,
    pub form: Form,
    /// The form was asked for although accounts are saved.
    pub use_form: bool,
    pub prepared: Option<Prepared>,
    /// Stays on screen until dismissed or a sign-in succeeds.
    pub error: Option<String>,
    pub delete_target: Option<String>,
    pub deleting: bool,
    pub explainer: bool,
    /// The automatic sign-in waits for this load.
    auto_wanted: bool,
    /// The session being ended because VRChat rejected it.
    recovering: Option<u64>,
    /// The automatic sign-in follows a session that was lost, so its success is news.
    recovered: bool,
    pub settings: settings::Settings,
}

impl Slice {
    fn begin(&mut self) -> u64 {
        self.attempt += 1;
        self.attempt
    }

    fn current(&self, attempt: u64) -> bool {
        self.attempt == attempt
    }

    /// Whether the page's sign-in controls must wait.
    #[must_use]
    pub(crate) fn restoring(&self) -> bool {
        matches!(self.settings.restore, settings::Restore::Preparing { .. })
            || self.settings.migration == settings::Migration::Working
    }

    pub fn busy(&self) -> bool {
        matches!(self.step, Step::Signing { .. } | Step::Challenge(_))
    }
}

pub static FEATURE: Feature = Feature {
    page: |s, k, layer, route| (route == Route::Login).then(|| page::page(s, k, layer)),
    overlays: dialogs::build,
    on_event,
    ..Feature::named("login")
};

fn on_event(s: &mut State, event: &Event, _tx: &mut rune::Tx) {
    if event.name == "profileRestoreProgress" {
        transfer::restore_progress(s, event);
    }
}
