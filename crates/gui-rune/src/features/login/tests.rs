//! What a user would notice about signing in.

use rune::{Env, Runtime};
use vrcx_0_application_core::RuntimeVrchatAuthFailurePayload;
use vrcx_0_application::auth::{
    LoginSessionState, SavedAuthAutoLoginStatus, SavedAuthSnapshot, SavedCredentialSnapshot,
    SavedCredentialUser, SavedLoginParamsSnapshot, TwoFactorMethod,
};

use super::{accounts, auto, session, Flow, Step};
use crate::state::{Route, State};

fn account(id: &str, name: &str, password: bool) -> SavedCredentialSnapshot {
    SavedCredentialSnapshot {
        user: SavedCredentialUser {
            id: id.into(),
            display_name: Some(name.into()),
            username: None,
            icon_url: None,
        },
        login_params: SavedLoginParamsSnapshot {
            username: name.into(),
        },
        has_login_credentials: password,
        has_cookies: true,
    }
}

fn snapshot(delay: i64) -> SavedAuthSnapshot {
    SavedAuthSnapshot {
        last_user_logged_in: Some("usr_a".into()),
        saved_credentials_list: vec![account("usr_a", "Ada", true), account("usr_b", "Bo", false)],
        auto_login_delay_enabled: delay > 0,
        auto_login_delay_seconds: delay,
        auto_login_status: SavedAuthAutoLoginStatus::Available,
        auto_login_reason: String::new(),
    }
}

fn signed_out() -> State {
    State {
        signed_in: false,
        route: Route::Login,
        ..State::default()
    }
}

fn window(state: State) -> Runtime<State> {
    Runtime::new(
        state,
        crate::shell::view,
        (880.0, 900.0),
        Env::new(true, 1.0),
    )
}

#[test]
fn the_saved_snapshot_restores_the_last_account_at_once() {
    let mut s = signed_out();
    s.features.login.snapshot = Some(snapshot(0));
    auto::attempt(&mut s);
    assert!(matches!(&s.features.login.step, Step::Signing { account: Some(id) } if id == "usr_a"));
    assert_eq!(s.backend.calls(), ["vrchat_auth_auto_login_start"]);
}

#[test]
fn a_delayed_restore_counts_down_and_can_be_cancelled() {
    let mut s = signed_out();
    s.features.login.snapshot = Some(snapshot(30));
    auto::attempt(&mut s);
    // The delay never exceeds ten seconds.
    assert!(matches!(
        s.features.login.step,
        Step::Countdown { left: 10 }
    ));
    let attempt = s.features.login.attempt;
    auto::cancel_countdown(&mut s);
    auto::tick(&mut s, attempt);
    assert!(matches!(s.features.login.step, Step::Idle));
    assert!(!s.backend.calls().contains(&"vrchat_auth_auto_login_start"));
}

#[test]
fn an_empty_form_is_refused_with_both_fields_named() {
    let mut s = signed_out();
    accounts::submit(&mut s);
    assert!(s.features.login.form.username_error.is_some());
    assert!(s.features.login.form.password_error.is_some());
    assert!(s.backend.calls().is_empty());
}

#[test]
fn an_account_without_a_password_opens_the_form_filled_in() {
    let mut s = signed_out();
    s.features.login.snapshot = Some(snapshot(0));
    accounts::sign_in_saved(&mut s, "usr_b");
    assert!(s.features.login.use_form);
    assert_eq!(s.features.login.form.username.text, "Bo");
    assert!(s.backend.calls().is_empty());
}

#[test]
fn a_challenge_asks_for_the_code_and_sends_it_once() {
    let mut s = signed_out();
    session::begin(
        &mut s,
        Flow::Saved {
            user_id: "usr_a".into(),
            name: "Ada".into(),
        },
    );
    let attempt = s.features.login.attempt;
    let state = LoginSessionState::Challenge {
        attempt_id: "1".into(),
        mode: TwoFactorMethod::Totp,
        methods: Vec::new(),
        error: None,
    };
    session::land(&mut s, attempt, state);
    let mut rt = window(s);
    rt.frame(0.0);
    assert!(rt.find("login-code").is_some());
    if let Step::Challenge(challenge) = &mut rt.state.features.login.step {
        challenge.code = rune::TextEdit::new("123456");
    }
    session::submit_code(&mut rt.state);
    session::submit_code(&mut rt.state);
    let sent = rt
        .state
        .backend
        .calls()
        .iter()
        .filter(|c| **c == "vrchat_auth_session_respond")
        .count();
    assert_eq!(sent, 1);
}

#[test]
fn a_late_answer_from_an_abandoned_sign_in_is_ignored() {
    let mut s = signed_out();
    session::begin(&mut s, Flow::Device);
    let stale = s.features.login.attempt;
    session::cancel(&mut s);
    session::land(&mut s, stale, LoginSessionState::Cancelled);
    assert!(s.features.login.error.is_none());
}

#[test]
fn signing_out_asks_the_host_to_end_the_session() {
    let mut s = signed_out();
    accounts::request_sign_out(&mut s);
    assert!(s.ui.confirm.is_some());
    assert!(s.backend.calls().is_empty());
}

#[test]
fn the_page_offers_each_saved_account_and_the_two_ways_in() {
    let mut s = signed_out();
    s.features.login.snapshot = Some(snapshot(0));
    let mut rt = window(s);
    rt.frame(0.0);
    for key in [
        "login-account-usr_a",
        "login-account-usr_b",
        "login-other",
        "login-migrate",
    ] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    rt.state.features.login.use_form = true;
    rt.frame(0.0);
    for key in ["login-submit", "login-qr-start", "login-back"] {
        assert!(rt.find(key).is_some(), "{key}");
    }
}

#[test]
fn the_qr_countdown_reads_as_minutes() {
    assert_eq!(super::qr_card::remaining(125_000, 0), "2:05");
    assert_eq!(super::qr_card::remaining(0, 10_000), "0:00");
}

#[test]
fn a_system_locale_picks_a_shipped_language() {
    assert_eq!(super::settings::language_code("zh_TW.UTF-8"), "zh-TW");
    assert_eq!(super::settings::language_code("de_DE@euro"), "de");
    assert_eq!(super::settings::language_code("xx"), "en");
}

#[test]
fn only_a_rejection_of_the_current_session_ends_it() {
    let mut s = State::default();
    s.store.session = Some(crate::store::Session {
        user_id: "usr_a".into(),
        generation: 3,
        endpoint: "https://api.vrchat.cloud/api/1/".into(),
        ..crate::store::Session::default()
    });
    let failure = |status_code: i32, generation: u64| -> RuntimeVrchatAuthFailurePayload {
        serde_json::from_value(serde_json::json!({
            "ownerUserId": "usr_a",
            "endpoint": "https://api.vrchat.cloud/api/1",
            "authScopeGeneration": generation,
            "path": "auth/user",
            "statusCode": status_code,
            "reason": "",
        }))
        .expect("a failure")
    };
    assert!(super::recovery::invalidation(&s, &failure(401, 3)).is_some());
    assert!(super::recovery::invalidation(&s, &failure(500, 3)).is_none());
    assert!(super::recovery::invalidation(&s, &failure(401, 2)).is_none());
}
