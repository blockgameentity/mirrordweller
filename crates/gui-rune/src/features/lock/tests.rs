//! What a user would notice about the lock.

use rune::{Env, Runtime, TextEdit};
use vrcx_0_runtime_host_desktop::PrivacyLockOutcome;

use super::{actions, recovery, Qr, Snapshot, View};
use crate::privacylock::Phase;
use crate::state::State;
use crate::store::Session;

fn signed_in(locked: bool, has_password: bool) -> State {
    let mut s = State::default();
    s.store.session = Some(Session {
        user_id: "usr_a".into(),
        ..Session::default()
    });
    s.features.lock.snapshot = Snapshot {
        revision: 2,
        user_id: "usr_a".into(),
        locked,
        has_password,
    };
    actions::sync(&mut s);
    s
}

fn window(state: State) -> Runtime<State> {
    Runtime::new(
        state,
        crate::shell::view,
        (880.0, 700.0),
        Env::new(true, 1.0),
    )
}

#[test]
fn the_window_is_covered_until_the_hosts_answer_for_this_account_is_in() {
    let mut s = signed_in(false, true);
    assert_eq!(s.privacy_lock.phase, Phase::Off);
    s.features.lock.snapshot.user_id = "usr_other".into();
    actions::sync(&mut s);
    assert_eq!(s.privacy_lock.phase, Phase::Pending);
    s.store.session = None;
    actions::sync(&mut s);
    assert_eq!(s.privacy_lock.phase, Phase::Off);
}

#[test]
fn an_older_snapshot_cannot_unlock() {
    let mut s = signed_in(true, true);
    actions::apply(
        &mut s,
        Snapshot {
            revision: 1,
            user_id: "usr_a".into(),
            ..Snapshot::default()
        },
    );
    actions::sync(&mut s);
    assert_eq!(s.privacy_lock.phase, Phase::Locked);
}

#[test]
fn a_locked_window_shows_only_the_lock() {
    let mut s = signed_in(true, true);
    s.ui.toasts.info("secret");
    let mut rt = window(s);
    rt.frame(0.0);
    assert!(rt.find("lock-code").is_some());
    assert!(rt.find("lock-sign-out").is_some());
    assert!(rt.find("page-head").is_none());
    assert!(rt.find("toast-1").is_none());
}

#[test]
fn the_fourth_digit_unlocks_and_fewer_do_nothing() {
    let mut s = signed_in(true, true);
    s.features.lock.unlock = TextEdit::new("123");
    actions::unlock(&mut s);
    assert!(s.backend.calls().is_empty());
    s.features.lock.unlock = TextEdit::new("1234");
    actions::unlock(&mut s);
    actions::unlock(&mut s);
    assert_eq!(s.backend.calls(), ["app_privacy_lock_unlock"]);
}

#[test]
fn a_new_password_must_be_complete_and_confirmed() {
    let errors = actions::validate("", "12", "13", View::Change);
    assert!(errors.next.is_some() && errors.confirm.is_some() && errors.current.is_some());
    assert_eq!(
        actions::validate("", "1234", "1234", View::Create),
        Default::default()
    );
}

#[test]
fn locking_without_a_password_offers_to_set_one() {
    let mut s = signed_in(false, false);
    actions::open_dialog(&mut s, true);
    assert_eq!(actions::view(&s), View::Create);
    let mut rt = window(s);
    rt.frame(0.0);
    assert!(rt.find("lock-next").is_some());
    assert!(rt.find("lock-current").is_none());
}

#[test]
fn an_abandoned_qr_round_is_ignored() {
    let mut s = signed_in(true, true);
    recovery::start_qr(&mut s);
    recovery::cancel_qr(&mut s);
    recovery::qr_finished(&mut s, 1, Ok(PrivacyLockOutcome::DeviceCodeExpired));
    assert_eq!(s.features.lock.qr, Qr::Idle);
}

#[test]
fn the_settings_button_opens_the_dialog_and_closing_lowers_its_flag() {
    let mut s = signed_in(false, true);
    s.privacy_lock.open = true;
    actions::close_dialog(&mut s);
    assert!(!s.privacy_lock.open);
    s.privacy_lock.open = true;
    let mut rt = window(s);
    rt.frame(0.0);
    assert!(rt.find("lock-current").is_some());
}
