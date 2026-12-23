//! Restoring the last session when the window opens
//! (`useLoginAutoLogin.ts`, `authAutoLoginService.ts`).

use std::convert::Infallible;
use std::time::Duration;

use rune::Tx;
use vrcx_0_application::auth::{
    AutoLoginOutcome, AutoLoginStartInput, AutoLoginTerminalOutcome, LoginSessionState,
    SavedAuthSnapshot,
};

use super::{accounts, session, settings, Flow, Prepared, Step};
use crate::i18n;
use crate::state::State;

const MAX_DELAY_SECONDS: i64 = 10;

/// Loads what the sign-in page needs and restores the last session. Call once,
/// after the backend is up.
pub fn start(s: &mut State, tx: &mut Tx) {
    // Signing in writes to the database, which may still be upgrading.
    if crate::features::maintenance::database_held(s) {
        return;
    }
    settings::load(s, tx);
    s.features.login.auto_wanted = true;
    accounts::refresh_accounts(s, tx);
}

/// Attempts the automatic sign-in the snapshot allows. A no-op when nothing is
/// restorable or the user is already doing something.
pub(super) fn attempt(s: &mut State) {
    let login = &s.features.login;
    let Some(snapshot) = &login.snapshot else {
        return;
    };
    if s.store.session.is_some()
        || !matches!(login.step, Step::Idle)
        || login.qr != super::QrView::Closed
    {
        return;
    }
    let Some(user_id) = eligible(snapshot) else {
        return;
    };
    let delay = if snapshot.auto_login_delay_enabled {
        snapshot
            .auto_login_delay_seconds
            .clamp(0, MAX_DELAY_SECONDS) as u64
    } else {
        0
    };
    let attempt = s.features.login.begin();
    s.features.login.flow = Some(Flow::Auto { user_id });
    if delay == 0 {
        run(s, attempt);
    } else {
        s.features.login.step = Step::Countdown { left: delay };
        wait(s, attempt);
    }
}

/// The account to restore: the last user, by cookie and then by saved password.
/// Without a last user there is nothing to fall back to either.
pub(super) fn eligible(snapshot: &SavedAuthSnapshot) -> Option<String> {
    let last = snapshot
        .last_user_logged_in
        .as_deref()
        .unwrap_or_default()
        .trim();
    (!last.is_empty()).then(|| last.to_owned())
}

fn wait(s: &mut State, attempt: u64) {
    s.backend.call(
        "auth_auto_login_delay",
        |_host| async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            Ok::<_, Infallible>(())
        },
        move |s, _result, _tx| tick(s, attempt),
    );
}

pub(super) fn tick(s: &mut State, attempt: u64) {
    if !s.features.login.current(attempt) {
        return;
    }
    let Step::Countdown { left } = s.features.login.step else {
        return;
    };
    if left <= 1 {
        run(s, attempt);
    } else {
        s.features.login.step = Step::Countdown { left: left - 1 };
        wait(s, attempt);
    }
}

/// Stops the countdown. Anything the user does on the page calls this.
pub(super) fn cancel_countdown(s: &mut State) {
    if matches!(s.features.login.step, Step::Countdown { .. }) {
        s.features.login.begin();
        s.features.login.step = Step::Idle;
        s.features.login.flow = None;
    }
}

fn run(s: &mut State, attempt: u64) {
    let Some(Flow::Auto { user_id }) = s.features.login.flow.clone() else {
        return;
    };
    s.features.login.step = Step::Signing {
        account: Some(user_id.clone()),
    };
    s.backend.call(
        "vrchat_auth_auto_login_start",
        move |host| async move { host.start_auto_login(AutoLoginStartInput { user_id }).await },
        move |s, result, _tx| landed(s, attempt, result),
    );
}

pub(super) fn landed(s: &mut State, attempt: u64, result: Result<AutoLoginOutcome, String>) {
    if !s.features.login.current(attempt) {
        return;
    }
    match result {
        Err(error) => {
            session::idle(s);
            s.features.login.error = Some(session::error_message(
                &error,
                &i18n::display("message.auth.auto_login_failed"),
            ));
        }
        Ok(AutoLoginOutcome::Session(state)) => {
            if matches!(state, LoginSessionState::Cancelled) {
                session::idle(s);
                return;
            }
            session::land(s, attempt, state);
        }
        Ok(AutoLoginOutcome::Terminal(AutoLoginTerminalOutcome::Throttled { snapshot })) => {
            session::idle(s);
            accounts::apply(s, *snapshot);
            s.features.login.error = Some(i18n::display("message.auth.auto_login_failed"));
        }
        Ok(AutoLoginOutcome::Terminal(AutoLoginTerminalOutcome::Expired { snapshot })) => {
            let user_id = match &s.features.login.flow {
                Some(Flow::Auto { user_id }) => user_id.clone(),
                _ => String::new(),
            };
            session::idle(s);
            let expired = snapshot
                .saved_credentials_list
                .iter()
                .any(|entry| entry.user.id == user_id && !entry.has_login_credentials);
            accounts::apply(s, *snapshot);
            if expired {
                accounts::prepare(s, &user_id);
                s.features.login.prepared = Some(Prepared {
                    user_id,
                    expired: true,
                });
            }
        }
    }
}
