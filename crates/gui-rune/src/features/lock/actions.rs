//! What the lock does: mirror the host, engage, unlock, set, change, remove and
//! the password recovery (`privacyLockService.ts`).

use rune::Tx;
use vrcx_0_runtime_host_desktop::{PrivacyLockOutcome, PrivacyLockSnapshot};

use super::recovery::{cancel_qr, start_qr};
use super::{phase, Errors, Method, Open, Snapshot, View, CODE_LENGTH};
use crate::i18n;
use crate::privacylock::Phase;
use crate::state::State;

fn snapshot_of(snapshot: PrivacyLockSnapshot) -> Snapshot {
    Snapshot {
        revision: snapshot.revision,
        user_id: snapshot.user_id,
        locked: snapshot.locked,
        has_password: snapshot.has_password,
    }
}

/// Stores a snapshot, unless a newer one already arrived.
pub(super) fn apply(s: &mut State, snapshot: Snapshot) {
    if snapshot.revision >= s.features.lock.snapshot.revision {
        s.features.lock.snapshot = snapshot;
    }
}

/// Brings `s.privacy_lock` up to date with the session and the host.
pub(super) fn sync(s: &mut State) {
    let me = s.store.me().to_owned();
    // The snapshot is in memory; reading it here closes the gap before the
    // first event for a new account.
    if !me.is_empty() && s.features.lock.snapshot.user_id != me {
        if let Some(host) = s.backend.host() {
            let snapshot = snapshot_of(host.privacy_lock().snapshot());
            apply(s, snapshot);
        }
    }
    let next = phase(&me, &s.features.lock.snapshot);
    s.privacy_lock.has_password = !me.is_empty() && s.features.lock.snapshot.has_password;
    let was = s.privacy_lock.phase;
    s.privacy_lock.phase = next;
    if was.covering() != next.covering() {
        let lock = &mut s.features.lock;
        lock.clear_fields();
        lock.recovering = false;
        lock.method = None;
        lock.signing_out = false;
        lock.submitting = false;
        cancel_qr(s);
        if next.covering() {
            s.ui.open = None;
            s.privacy_lock.open = false;
        }
    }
}

/// Locks now, or opens the setup dialog when there is no password yet
/// (`requestPrivacyLock`).
pub fn request(s: &mut State, _tx: &mut Tx) {
    if s.features.lock.snapshot.has_password {
        engage(s);
    } else {
        open_dialog(s, true);
    }
}

/// Opens the set / change / remove dialog.
pub fn open_dialog(s: &mut State, engage_after: bool) {
    let lock = &mut s.features.lock;
    lock.clear_fields();
    lock.method = None;
    lock.dialog = Some(Open {
        view: None,
        engage_after,
    });
    s.ui.open = None;
    s.privacy_lock.open = false;
}

pub(super) fn close_dialog(s: &mut State) {
    if s.features.lock.submitting {
        return;
    }
    s.features.lock.dialog = None;
    s.privacy_lock.open = false;
    s.features.lock.clear_fields();
    s.features.lock.method = None;
    cancel_qr(s);
    if s.ui.is_open(super::DIALOG) {
        s.ui.open = None;
    }
}

/// Switches the open dialog's form; also adopts a dialog opened by name.
pub(super) fn show(s: &mut State, view: View) {
    let engage_after = s
        .features
        .lock
        .dialog
        .as_ref()
        .is_some_and(|open| open.engage_after);
    s.features.lock.clear_fields();
    s.features.lock.method = None;
    cancel_qr(s);
    s.features.lock.dialog = Some(Open {
        view: Some(view),
        engage_after,
    });
}

/// The form on screen.
pub(super) fn view(s: &State) -> View {
    s.features
        .lock
        .dialog
        .as_ref()
        .and_then(|open| open.view)
        .unwrap_or(if s.features.lock.snapshot.has_password {
            View::Change
        } else {
            View::Create
        })
}

/// Whether the account's password is saved, so it can prove who is asking.
pub(super) fn has_saved_password(s: &State) -> bool {
    let me = s.store.me();
    crate::features::login::saved_accounts(s)
        .iter()
        .any(|entry| entry.user.id == me && entry.has_login_credentials)
}

/// The recovery method shown. `fallback` is used until one is picked.
pub(super) fn method(s: &State, fallback: Method) -> Method {
    s.features.lock.method.unwrap_or(fallback)
}

pub(super) fn pick_method(s: &mut State, method: Method) {
    s.features.lock.method = Some(method);
    s.features.lock.errors = Errors::default();
    s.features.lock.account.clear();
    if method == Method::Qr {
        start_qr(s);
    } else {
        cancel_qr(s);
    }
}

/// `privacyLockOutcomeMessage`; `None` when it worked.
pub(super) fn outcome_message(outcome: &PrivacyLockOutcome) -> Option<String> {
    let key = match outcome {
        PrivacyLockOutcome::Ok { .. } => return None,
        PrivacyLockOutcome::WrongPassword => "privacy_lock.error.wrong_password",
        PrivacyLockOutcome::AccountPasswordUnavailable => {
            "privacy_lock.error.account_password_unavailable"
        }
        PrivacyLockOutcome::PasswordNotSet => "privacy_lock.error.password_not_set",
        PrivacyLockOutcome::PasswordAlreadySet => "privacy_lock.error.password_already_set",
        PrivacyLockOutcome::NoActiveSession => "privacy_lock.error.no_session",
        PrivacyLockOutcome::AccountMismatch => "privacy_lock.error.account_mismatch",
        PrivacyLockOutcome::DeviceCodeExpired => "device_login.expired_title",
        PrivacyLockOutcome::DeviceDenied => "device_login.denied",
        PrivacyLockOutcome::DeviceFailed { reason } if !reason.is_empty() => {
            return Some(reason.clone())
        }
        PrivacyLockOutcome::DeviceFailed { .. } => "device_login.failed_title",
        PrivacyLockOutcome::Cancelled => "privacy_lock.error.verification_cancelled",
    };
    Some(i18n::display(key))
}

/// Takes a successful outcome's snapshot; `Err` is the message to show.
pub(super) fn accept(
    s: &mut State,
    result: Result<PrivacyLockOutcome, String>,
) -> Result<(), (bool, String)> {
    match result {
        Ok(PrivacyLockOutcome::Ok { snapshot }) => {
            apply(s, snapshot_of(snapshot));
            sync(s);
            Ok(())
        }
        Ok(other) => Err((
            other == PrivacyLockOutcome::WrongPassword,
            outcome_message(&other).unwrap_or_default(),
        )),
        Err(error) => {
            let fallback = i18n::display("privacy_lock.error.failed");
            Err((
                false,
                if error.trim().is_empty() {
                    fallback
                } else {
                    error
                },
            ))
        }
    }
}

pub(super) fn engage(s: &mut State) {
    s.backend.blocking(
        "app_privacy_lock_engage",
        |host| host.privacy_lock().engage(),
        |s, result, _tx| {
            if let Err((_, message)) = accept(s, result) {
                s.ui.toasts.error(message);
            }
        },
    );
}

pub(super) fn unlock(s: &mut State) {
    let lock = &mut s.features.lock;
    let code = lock.unlock.text.clone();
    if lock.submitting || code.chars().count() != CODE_LENGTH {
        return;
    }
    lock.submitting = true;
    lock.unlock_error = None;
    s.backend.blocking(
        "app_privacy_lock_unlock",
        move |host| host.privacy_lock().unlock(&code),
        |s, result, _tx| {
            s.features.lock.submitting = false;
            if let Err((_, message)) = accept(s, result) {
                s.features.lock.unlock.clear();
                s.features.lock.unlock_error = Some(message);
            }
        },
    );
}

/// The checks before a new password is sent (`validateNewPassword`).
pub(super) fn validate(current: &str, next: &str, confirm: &str, view: View) -> Errors {
    let short = |value: &str| value.chars().count() != CODE_LENGTH;
    Errors {
        next: short(next).then(|| {
            i18n::display_with(
                "privacy_lock.error.incomplete",
                &[("count", &CODE_LENGTH.to_string())],
            )
        }),
        confirm: (confirm != next).then(|| i18n::display("privacy_lock.error.mismatch")),
        current: (view == View::Change && short(current))
            .then(|| i18n::display("privacy_lock.error.current_required")),
        ..Errors::default()
    }
}

/// The dialog's main button.
pub(super) fn submit(s: &mut State) {
    if s.features.lock.submitting {
        return;
    }
    let view = view(s);
    if view == View::Clear {
        if has_saved_password(s) && method(s, Method::Password) == Method::Password {
            clear_with_password(s);
        }
        return;
    }
    let lock = &mut s.features.lock;
    let errors = validate(
        &lock.current.text,
        &lock.next.text,
        &lock.confirm.text,
        view,
    );
    if errors != Errors::default() {
        lock.errors = errors;
        return;
    }
    lock.submitting = true;
    lock.errors = Errors::default();
    let (current, next) = (lock.current.text.clone(), lock.next.text.clone());
    let engage_after =
        view == View::Create && lock.dialog.as_ref().is_some_and(|open| open.engage_after);
    let name = if view == View::Change {
        "app_privacy_lock_password_change"
    } else {
        "app_privacy_lock_password_set"
    };
    s.backend.blocking(
        name,
        move |host| {
            if view == View::Change {
                host.privacy_lock().change_password(&current, &next)
            } else {
                host.privacy_lock().set_password(&next)
            }
        },
        move |s, result, _tx| {
            s.features.lock.submitting = false;
            match accept(s, result) {
                Ok(()) => {
                    close_dialog(s);
                    s.ui.toasts.success(i18n::display(if view == View::Change {
                        "privacy_lock.toast.changed"
                    } else {
                        "privacy_lock.toast.set"
                    }));
                    if engage_after {
                        engage(s);
                    }
                }
                Err((wrong_password, message)) => {
                    let errors = &mut s.features.lock.errors;
                    if wrong_password {
                        errors.current = Some(message);
                    } else {
                        errors.form = Some(message);
                    }
                }
            }
        },
    );
}

/// Removes the lock with the saved VRChat password, from the dialog or the
/// lock screen.
pub(super) fn clear_with_password(s: &mut State) {
    let lock = &mut s.features.lock;
    if lock.submitting {
        return;
    }
    let password = lock.account.text.clone();
    if password.is_empty() {
        lock.errors.account = Some(i18n::display(
            "privacy_lock.error.account_password_required",
        ));
        return;
    }
    lock.submitting = true;
    lock.errors = Errors::default();
    s.backend.blocking(
        "app_privacy_lock_password_clear",
        move |host| host.privacy_lock().clear_with_account_password(&password),
        |s, result, _tx| {
            s.features.lock.submitting = false;
            match accept(s, result) {
                Ok(()) => cleared(s),
                Err((_, message)) => {
                    s.features.lock.account.clear();
                    s.features.lock.errors.account = Some(message);
                }
            }
        },
    );
}

pub(super) fn cleared(s: &mut State) {
    close_dialog(s);
    s.ui.toasts
        .success(i18n::display("privacy_lock.toast.cleared"));
}

/// Signing out from the lock screen.
pub(super) fn sign_out(s: &mut State, tx: &mut Tx) {
    if s.features.lock.signing_out {
        return;
    }
    s.features.lock.signing_out = true;
    crate::features::login::sign_out(s, tx);
}

pub(super) fn is_signing_out(s: &State) -> bool {
    s.features.lock.signing_out
}

pub(super) fn covering(s: &State) -> Option<Phase> {
    s.privacy_lock
        .phase
        .covering()
        .then_some(s.privacy_lock.phase)
}
