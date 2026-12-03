use super::*;

/// `showSubmit`: the clear view only submits when an account password can be
/// entered.
#[must_use]
pub fn show_submit(view: View, has_saved_account_password: bool) -> bool {
    view != View::Clear || has_saved_account_password
}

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

impl LockState {
    /// The view the dialog shows.
    #[must_use]
    pub fn active_view(&self) -> View {
        self.view.unwrap_or_else(|| default_view(self.has_password))
    }

    /// `handleOpenChange`: closing while a request runs is refused.
    pub fn close(&mut self) {
        if self.submitting {
            return;
        }
        self.open = false;
        self.view = None;
        self.form.reset();
        self.errors = Errors::default();
    }

    /// Records the outcome of a submit, placing a wrong password's error on the
    /// field it came from.
    pub fn apply_outcome(&mut self, outcome: &Outcome) {
        self.submitting = false;
        let Some(key) = outcome.message_key() else {
            self.errors = Errors::default();
            return;
        };
        let message = key.to_owned();
        if *outcome == Outcome::WrongPassword {
            if self.active_view() == View::Clear {
                self.errors.account = Some(message);
            } else {
                self.errors.current = Some(message);
            }
        } else {
            self.errors.form = Some(message);
        }
    }

    /// A successful save: the new state, the dialog closed, and the lock
    /// engaged when that was the reason the dialog opened.
    pub fn saved(&mut self, view: View) -> bool {
        self.has_password = view != View::Clear;
        if view == View::Clear {
            self.phase = Phase::Off;
        }
        self.open = false;
        self.view = None;
        self.form.reset();
        self.errors = Errors::default();
        self.submitting = false;
        view == View::Create && self.engage_after_setup
    }

    /// Opens the clear view, choosing the recovery route that is available.
    pub fn open_clear(&mut self) {
        self.view = Some(View::Clear);
        self.form.reset();
        self.errors = Errors::default();
        self.clear_with_qr = !self.has_saved_account_password;
    }

    /// A successful unlock.
    pub fn unlocked(&mut self) {
        self.phase = Phase::Off;
        self.form.reset();
        self.errors = Errors::default();
        self.submitting = false;
    }
}
pub(super) fn label(p: &Palette, key: &str, value: &str) -> El {
    text(value.to_owned())
        .key(key)
        .font(type_::LABEL)
        .color(p.theme.text_secondary)
}

pub(super) fn action(p: &Palette, key: &str, value: &str, enabled: bool) -> El {
    text(value.to_owned())
        .key(key)
        .role("button")
        .label(value.to_owned())
        .focusable(enabled)
        .font(type_::LABEL)
        .color(if enabled { p.theme.text } else { p.theme.text_secondary })
}

/// The unlock form: the six-digit code and the forgot link.
pub(super) fn unlock_form(s: &crate::State, p: &Palette) -> El {
    let lock = &s.privacy_lock;
    let mut body = col()
        .key("privacy-lock-unlock")
        .w_full()
        .gap(space::S1)
        .items_center()
        .child(label(p, "privacy-lock-code-label", crate::i18n::label("privacy_lock.field.password")))
        .child(
            text_input(&lock.form.current, TextStyle::new(20.0, 400.0))
                .key("privacy-lock-code")
                .label(crate::i18n::display("privacy_lock.field.password"))
                .single_line()
                .secure()
                .w(200.0)
                .padding(space::S1)
                .radius(radius::SM)
                .fill(p.theme.card)
                .color(p.theme.text)
                .on_edit(|s: &mut crate::State| &mut s.privacy_lock.form.current),
        );
    if let Some(error) = &lock.errors.form {
        body = body.child(
            text(error.clone())
                .key("privacy-lock-error")
                .font(type_::MONO_CAPTION)
                .color(p.accent),
        );
    }
    body = body.child(
        action(p, "privacy-lock-unlock-submit", "Unlock", !lock.submitting)
            .on_press(|s: &mut crate::State| {
                if s.privacy_lock.form.current.text.chars().count() == LOCK_CODE_LENGTH {
                    s.privacy_lock.unlocked();
                } else {
                    s.privacy_lock.errors.form =
                        Some("privacy_lock.error.incomplete".to_owned());
                }
            }),
    );
    body.child(
        action(p, "privacy-lock-forgot", "privacy_lock.action.forgot", true)
            .on_press(|s: &mut crate::State| s.privacy_lock.view = Some(View::Clear)),
    )
}

#[path = "privacylock_part.rs"]
mod part;
pub use part::*;
