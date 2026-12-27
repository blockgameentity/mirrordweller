//! One sign-in attempt: password and saved accounts, two-factor, QR approval
//!
//! and what follows success or failure (`authExecutionService.ts`).

use std::convert::Infallible;
use std::time::Duration;

use rune::TextEdit;
use vrcx_0_application::auth::{
    LoginFailureKind, LoginSessionCancelInput, LoginSessionRespondInput, LoginSessionStartInput,
    LoginSessionState, TwoFactorMethod,
};

use super::{accounts, Challenge, Flow, QrView, Step};
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

/// Starts `flow`, superseding anything already running.
pub(super) fn begin(s: &mut State, flow: Flow) {
    let attempt = s.features.login.begin();
    let account = match &flow {
        Flow::Saved { user_id, .. } | Flow::Auto { user_id } => Some(user_id.clone()),
        Flow::Password(_) | Flow::Device => None,
    };
    let input = flow.input();
    s.features.login.error = None;
    s.features.login.step = if matches!(flow, Flow::Device) {
        s.features.login.qr = QrView::Starting;
        Step::Idle
    } else {
        s.features.login.qr = QrView::Closed;
        Step::Signing { account }
    };
    s.features.login.flow = Some(flow);
    start_session(s, attempt, input);
}

fn start_session(s: &mut State, attempt: u64, input: LoginSessionStartInput) {
    s.backend.call(
        "vrchat_auth_session_start",
        move |host| async move { Ok::<_, Infallible>(host.start_login_session(input).await) },
        move |s, result, _tx| {
            if let Ok(state) = result {
                land(s, attempt, state);
            }
        },
    );
}

/// What VRChat answered to a start or a response.
pub(super) fn land(s: &mut State, attempt: u64, state: LoginSessionState) {
    if !s.features.login.current(attempt) {
        return;
    }
    match state {
        LoginSessionState::Authenticated { snapshot, .. } => {
            if let Some(snapshot) = snapshot {
                accounts::apply(s, *snapshot);
            }
            succeeded(s);
        }
        LoginSessionState::Challenge {
            attempt_id,
            mode,
            error,
            ..
        } => {
            challenge(s, attempt_id, mode, error.is_some());
        }
        LoginSessionState::DeviceApproval {
            attempt_id,
            verification_url,
            expires_at,
        } => {
            s.features.login.qr = QrView::Pending {
                attempt_id: attempt_id.clone(),
                url: verification_url,
                expires_at,
            };
            s.features.login.step = Step::Idle;
            respond(
                s,
                attempt,
                attempt_id,
                TwoFactorMethod::default(),
                String::new(),
            );
            tick(s, attempt);
        }
        LoginSessionState::Failed {
            reason,
            kind,
            snapshot,
        } => {
            let flow = s.features.login.flow.take();
            idle(s);
            if let Some(snapshot) = snapshot {
                accounts::apply(s, *snapshot);
            }
            failed(s, flow.as_ref(), &reason, kind);
        }
        LoginSessionState::Cancelled => {
            let device = matches!(s.features.login.flow, Some(Flow::Device));
            idle(s);
            if device {
                s.features.login.qr = QrView::Closed;
            } else {
                s.features.login.error = Some(crate::i18n::t("ui.login.cancelled", "The login session was cancelled."));
            }
        }
    }
}

/// Back to waiting for the user.
pub(super) fn idle(s: &mut State) {
    s.features.login.step = Step::Idle;
    s.features.login.flow = None;
}

fn failed(s: &mut State, flow: Option<&Flow>, reason: &str, kind: LoginFailureKind) {
    let message = match flow {
        Some(Flow::Saved { .. }) if kind == LoginFailureKind::InvalidCredentials => {
            i18n::display("view.auth.toast.saved_credentials_invalid")
        }
        Some(Flow::Saved { .. }) => error_message(
            reason,
            &i18n::display("view.auth.toast.failed_to_restore_the_saved_account"),
        ),
        Some(Flow::Auto { .. }) => {
            error_message(reason, &i18n::display("message.auth.auto_login_failed"))
        }
        _ => error_message(
            reason,
            &i18n::display("view.auth.toast.failed_to_authenticate"),
        ),
    };
    if matches!(flow, Some(Flow::Device)) {
        s.features.login.qr = if kind == LoginFailureKind::DeviceCodeExpired {
            QrView::Expired
        } else {
            QrView::Failed(message)
        };
    } else {
        s.features.login.error = Some(message);
    }
}

/// `getLoginErrorMessage`: VRChat's known sentences, translated.
pub(super) fn error_message(reason: &str, fallback: &str) -> String {
    let reason = reason.trim();
    if reason.is_empty() {
        return fallback.to_owned();
    }
    let bare = reason
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(reason);
    let key = match bare {
        "It looks like you're logging in from somewhere new! Check your email for a message from VRChat." => {
            "view.auth.toast.new_location_login"
        }
        "Invalid Username/Email or Password" => "view.auth.toast.invalid_credentials",
        "Missing Credentials" => "view.auth.toast.missing_credentials",
        "The stored browser session still requires interactive verification." => {
            "view.auth.toast.session_verification_required"
        }
        "2FA is required but no supported method was returned." => {
            "view.auth.toast.two_factor_unavailable"
        }
        _ => return reason.to_owned(),
    };
    i18n::display(key)
}

fn succeeded(s: &mut State) {
    let flow = s.features.login.flow.clone();
    let recovered = std::mem::take(&mut s.features.login.recovered);
    let message = match &flow {
        Some(Flow::Saved { name, .. }) => Some(i18n::display_with(
            "view.auth.dynamic.authenticated_and_prepared_the_session_for_value",
            &[("value", name)],
        )),
        // At every start it would only say what the window shows.
        Some(Flow::Auto { .. }) => recovered.then(|| i18n::display("message.auth.auto_login_success")),
        _ => Some(i18n::display("common.label.authenticated_and_prepared_the_session")),
    };
    if let Some(message) = message {
        s.ui.toasts.success(message);
    }
    let device = matches!(flow, Some(Flow::Device));
    finished(s);
    if device {
        offer_to_clear_password(s);
    }
    s.backend.call(
        "vrchat_auth_config_get",
        |host| async move { host.vrchat_config().get().await },
        |_s, _result, _tx| {
            // The call only warms the config cache; a failure is logged.
        },
    );
}

/// A session is up: forget the form and everything half done.
pub(super) fn finished(s: &mut State) {
    idle(s);
    let login = &mut s.features.login;
    login.begin();
    login.qr = QrView::Closed;
    login.form = super::Form::default();
    login.use_form = false;
    login.prepared = None;
    login.error = None;
    accounts::reload(s);
}

/// After a QR sign-in, a still-saved password is offered for removal.
fn offer_to_clear_password(s: &mut State) {
    let me = s.store.me().to_owned();
    let user_id = if me.is_empty() {
        s.features
            .login
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.last_user_logged_in.clone())
    } else {
        Some(me)
    };
    let Some(user_id) = user_id else { return };
    let saved = accounts::saved_accounts(s)
        .iter()
        .any(|entry| entry.user.id == user_id && entry.has_login_credentials);
    if saved {
        s.ui.confirm = Some(Confirm::new(
            i18n::display("device_login.saved_password.title"),
            i18n::display("device_login.saved_password.description"),
            i18n::display("device_login.saved_password.clear"),
            move |s, _tx| accounts::clear_password(s, user_id.clone()),
        ));
    }
}

fn challenge(s: &mut State, attempt_id: String, mode: TwoFactorMethod, rejected: bool) {
    let error = rejected.then(|| {
        i18n::display(match mode {
            TwoFactorMethod::EmailOtp => "prompt.email_otp.input_error",
            TwoFactorMethod::Otp => "prompt.otp.input_error",
            _ => "prompt.totp.input_error",
        })
    });
    s.features.login.step = Step::Challenge(Box::new(Challenge {
        attempt_id,
        mode,
        code: TextEdit::default(),
        busy: false,
        error,
    }));
}

/// Sends the typed code.
pub(super) fn submit_code(s: &mut State) {
    let attempt = s.features.login.attempt;
    let Step::Challenge(challenge) = &mut s.features.login.step else {
        return;
    };
    let code = challenge.code.text.trim().to_owned();
    if challenge.busy || code.is_empty() {
        return;
    }
    challenge.busy = true;
    challenge.error = None;
    let (id, mode) = (challenge.attempt_id.clone(), challenge.mode.clone());
    respond(s, attempt, id, mode, code);
}

fn respond(s: &mut State, attempt: u64, attempt_id: String, method: TwoFactorMethod, code: String) {
    let input = LoginSessionRespondInput {
        attempt_id,
        method,
        code,
    };
    s.backend.call(
        "vrchat_auth_session_respond",
        move |host| async move { Ok::<_, Infallible>(host.respond_login_session(input).await) },
        move |s, result, _tx| {
            if let Ok(state) = result {
                land(s, attempt, state);
            }
        },
    );
}

/// The dialog's second button: resend the e-mail code, or swap between the
/// authenticator app and a recovery code.
pub(super) fn other_method(s: &mut State) {
    let Some(flow) = s.features.login.flow.clone() else {
        return;
    };
    let Step::Challenge(challenge) = &mut s.features.login.step else {
        return;
    };
    match challenge.mode {
        TwoFactorMethod::EmailOtp => {
            challenge.busy = true;
            let attempt_id = challenge.attempt_id.clone();
            let attempt = s.features.login.attempt;
            let input = flow.input();
            s.backend.call(
                "vrchat_auth_session_cancel",
                move |host| async move {
                    host.cancel_login_session(LoginSessionCancelInput { attempt_id })
                        .await;
                    Ok::<_, Infallible>(host.start_login_session(input).await)
                },
                move |s, result, _tx| {
                    if let Ok(state) = result {
                        land(s, attempt, state);
                    }
                },
            );
        }
        TwoFactorMethod::Totp => swap(challenge, TwoFactorMethod::Otp),
        _ => swap(challenge, TwoFactorMethod::Totp),
    }
}

fn swap(challenge: &mut Challenge, mode: TwoFactorMethod) {
    challenge.mode = mode;
    challenge.code = TextEdit::default();
    challenge.error = None;
}

/// Gives up on a challenge or a QR code.
pub(super) fn cancel(s: &mut State) {
    let id = match (&s.features.login.step, &s.features.login.qr) {
        (Step::Challenge(challenge), _) => Some(challenge.attempt_id.clone()),
        (_, QrView::Pending { attempt_id, .. }) => Some(attempt_id.clone()),
        _ => None,
    };
    s.features.login.begin();
    s.features.login.qr = QrView::Closed;
    idle(s);
    if let Some(attempt_id) = id {
        s.backend
            .send("vrchat_auth_session_cancel", move |host| async move {
                host.cancel_login_session(LoginSessionCancelInput { attempt_id })
                    .await;
                Ok::<_, Infallible>(())
            });
    }
}

/// Redraws the QR countdown once a second while a code is shown.
fn tick(s: &mut State, attempt: u64) {
    s.backend.call(
        "auth_device_tick",
        |_host| async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            Ok::<_, Infallible>(())
        },
        move |s, _result, _tx| {
            if s.features.login.current(attempt)
                && matches!(s.features.login.qr, QrView::Pending { .. })
            {
                tick(s, attempt);
            }
        },
    );
}
