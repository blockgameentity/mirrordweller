//! Tests moved out of `privacylock.rs` so both files stay inside the
//! 400-line cap.

use super::*;



#[test]
fn the_phase_covers_only_while_checking_or_locked() {
    assert!(!Phase::Off.covering());
    assert!(Phase::Pending.covering());
    assert!(Phase::Locked.covering());
    assert_eq!(Phase::parse("locked"), Phase::Locked);
    assert_eq!(Phase::parse(" pending "), Phase::Pending);
    assert_eq!(Phase::parse("nonsense"), Phase::Off);
    assert_eq!(Phase::default(), Phase::Off);
    assert_eq!(Phase::Locked.key(), "locked");
}

#[test]
fn every_outcome_has_its_message() {
    assert_eq!(Outcome::Ok.message_key(), None);
    assert!(Outcome::Ok.is_ok());
    assert_eq!(
        Outcome::WrongPassword.message_key(),
        Some("privacy_lock.error.wrong_password")
    );
    assert_eq!(
        Outcome::AccountPasswordUnavailable.message_key(),
        Some("privacy_lock.error.account_password_unavailable")
    );
    assert_eq!(
        Outcome::PasswordNotSet.message_key(),
        Some("privacy_lock.error.password_not_set")
    );
    assert_eq!(
        Outcome::PasswordAlreadySet.message_key(),
        Some("privacy_lock.error.password_already_set")
    );
    assert_eq!(Outcome::NoActiveSession.message_key(), Some("privacy_lock.error.no_session"));
    assert_eq!(
        Outcome::AccountMismatch.message_key(),
        Some("privacy_lock.error.account_mismatch")
    );
    assert_eq!(
        Outcome::DeviceCodeExpired.message_key(),
        Some("device_login.expired_title")
    );
    assert_eq!(Outcome::DeviceDenied.message_key(), Some("device_login.denied"));
    assert_eq!(
        Outcome::Cancelled.message_key(),
        Some("privacy_lock.error.verification_cancelled")
    );
    // A device failure shows the backend's own reason when it has one.
    assert_eq!(
        Outcome::DeviceFailed("boom".into()).message_key(),
        Some("boom")
    );
    assert_eq!(Outcome::DeviceFailed("boom".into()).reason(), Some("boom"));
    assert_eq!(
        Outcome::DeviceFailed("  ".into()).message_key(),
        Some("device_login.failed_title")
    );
    assert_eq!(Outcome::DeviceFailed("".into()).reason(), None);
    assert_eq!(Outcome::WrongPassword.reason(), None);
    assert!(!Outcome::WrongPassword.is_ok());
}

#[test]
fn the_view_copy_matches_the_dialog() {
    assert_eq!(
        View::Create.copy(),
        (
            "privacy_lock.setup.create_title",
            "privacy_lock.setup.create_description",
            "privacy_lock.action.set"
        )
    );
    assert_eq!(View::Change.key(), "change");
    assert_eq!(default_view(true), View::Change);
    assert_eq!(default_view(false), View::Create);
    // Clearing only offers a submit when the account password is known.
    assert!(show_submit(View::Create, false));
    assert!(show_submit(View::Change, false));
    assert!(!show_submit(View::Clear, false));
    assert!(show_submit(View::Clear, true));
}

#[test]
fn the_password_rules_are_the_six_digit_code() {
    let mut form = Form::default();
    let errors = validate_new_password(&form, View::Create);
    assert_eq!(errors.next.as_deref(), Some("privacy_lock.error.incomplete"));
    assert!(errors.confirm.is_none(), "an empty pair matches");
    assert!(errors.current.is_none(), "create does not ask for the current code");
    assert!(!errors.is_clean());
    form.next.text = "123456".into();
    form.confirm.text = "123456".into();
    let errors = validate_new_password(&form, View::Create);
    assert!(errors.is_clean(), "{errors:?}");
    // Changing needs the current code, and a half typed one is not enough.
    let errors = validate_new_password(&form, View::Change);
    assert_eq!(errors.current.as_deref(), Some("privacy_lock.error.current_required"));
    form.current.text = "12345".into();
    assert!(validate_new_password(&form, View::Change).current.is_some());
    form.current.text = "654321".into();
    assert!(validate_new_password(&form, View::Change).is_clean());
    // A mismatched confirmation is its own error.
    form.confirm.text = "000000".into();
    assert_eq!(
        validate_new_password(&form, View::Change).confirm.as_deref(),
        Some("privacy_lock.error.mismatch")
    );
}

#[test]
fn a_wrong_password_lands_on_the_field_it_came_from() {
    let mut state = LockState { has_password: true, ..LockState::default() };
    state.submitting = true;
    state.apply_outcome(&Outcome::WrongPassword);
    assert_eq!(
        state.errors.current.as_deref(),
        Some("privacy_lock.error.wrong_password")
    );
    assert!(!state.submitting);
    // In the clear view the same outcome belongs to the account password.
    state.errors = Errors::default();
    state.view = Some(View::Clear);
    state.apply_outcome(&Outcome::WrongPassword);
    assert!(state.errors.current.is_none());
    assert_eq!(
        state.errors.account.as_deref(),
        Some("privacy_lock.error.wrong_password")
    );
    // Any other failure is a form error, and success clears them all.
    state.apply_outcome(&Outcome::NoActiveSession);
    assert_eq!(state.errors.form.as_deref(), Some("privacy_lock.error.no_session"));
    state.apply_outcome(&Outcome::Ok);
    assert!(state.errors.is_clean());
}

#[test]
fn saving_engages_the_lock_only_after_setup() {
    let mut state = LockState {
        engage_after_setup: true,
        open: true,
        ..LockState::default()
    };
    state.form.next.text = "123456".into();
    assert!(state.saved(View::Create));
    assert!(state.has_password);
    assert!(!state.open);
    assert!(state.form.next.text.is_empty());
    // Without the setup request nothing engages.
    let mut state = LockState::default();
    assert!(!state.saved(View::Create));
    assert!(state.has_password);
    // Changing keeps the code; clearing removes it and turns the phase off.
    let mut state = LockState {
        has_password: true,
        phase: Phase::Locked,
        ..LockState::default()
    };
    assert!(!state.saved(View::Change));
    assert!(state.has_password);
    state.saved(View::Clear);
    assert!(!state.has_password);
    assert_eq!(state.phase, Phase::Off);
}

#[test]
fn closing_is_refused_while_a_request_runs() {
    let mut state = LockState { open: true, submitting: true, ..LockState::default() };
    state.close();
    assert!(state.open);
    state.submitting = false;
    state.form.next.text = "123456".into();
    state.close();
    assert!(!state.open);
    assert!(state.form.next.text.is_empty());
    // Opening the clear view picks the recovery route that exists.
    let mut state = LockState { has_password: true, ..LockState::default() };
    state.open_clear();
    assert_eq!(state.active_view(), View::Clear);
    assert!(state.clear_with_qr, "no saved password means QR");
    state.has_saved_account_password = true;
    state.open_clear();
    assert!(!state.clear_with_qr);
    state.unlocked();
    assert_eq!(state.phase, Phase::Off);
}

#[test]
fn the_overlay_and_dialog_build() {
    use crate::theme;
    let p = theme::palette(true);
    let state = crate::State::default();
    let _ = overlay(&state, &p);
    let _ = dialog(&state, &p);
    let mut locked = crate::State::default();
    locked.privacy_lock.phase = Phase::Locked;
    locked.privacy_lock.errors.form = Some("x".into());
    let _ = overlay(&locked, &p);
    let mut clear = crate::State::default();
    clear.privacy_lock.has_password = true;
    clear.privacy_lock.view = Some(View::Clear);
    let _ = dialog(&clear, &p);
    clear.privacy_lock.has_saved_account_password = true;
    clear.privacy_lock.clear_with_qr = false;
    let _ = dialog(&clear, &p);
}
