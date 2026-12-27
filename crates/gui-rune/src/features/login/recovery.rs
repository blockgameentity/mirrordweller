//! The runtime lost the session (`authSessionRecoveryService.ts`).

use rune::Tx;
use vrcx_0_application::auth::LoginSessionEnd;
use vrcx_0_application_core::{RuntimeRealtimeTransportEpoch, RuntimeVrchatAuthFailurePayload};

use super::{accounts, auto, session::idle};
use crate::i18n;
use crate::state::State;

/// The runtime lost the session: say why and offer to sign in again.
pub fn auth_failed(s: &mut State, failure: &RuntimeVrchatAuthFailurePayload, _tx: &mut Tx) {
    let Some(end) = invalidation(s, failure) else {
        return;
    };
    let generation = failure.auth_scope_generation;
    if s.features.login.recovering == Some(generation) {
        return;
    }
    s.features.login.recovering = Some(generation);
    let attempt = s.features.login.begin();
    let requires_login = accounts::saved_accounts(s).iter().any(|entry| {
        entry.user.id == failure.owner_user_id.as_str() && !entry.has_login_credentials
    });
    let detail = if requires_login {
        "message.auth.session_requires_login"
    } else {
        "message.auth.session_restore_available"
    };
    s.ui.toasts.error(format!(
        "{}. {}",
        i18n::display("message.auth.session_expired").trim_end_matches('.'),
        i18n::display(detail)
    ));
    s.backend.call(
        "vrchat_auth_session_end",
        move |host| async move { host.end_login_session(end).await },
        move |s, result, _tx| {
            s.features.login.recovering = None;
            if !s.features.login.current(attempt) {
                return;
            }
            match result {
                // `None`: the session had already moved on.
                Ok(None) => {}
                Ok(Some(snapshot)) => {
                    idle(s);
                    accounts::apply(s, snapshot);
                    s.features.login.recovered = true;
                    auto::attempt(s);
                }
                Err(error) => s.features.login.error = Some(error),
            }
        },
    );
}

/// How to end the session `failure` invalidates, or `None` when the failure is
/// about something else or a session that is already gone.
pub(super) fn invalidation(
    s: &State,
    failure: &RuntimeVrchatAuthFailurePayload,
) -> Option<LoginSessionEnd> {
    let transport: Option<RuntimeRealtimeTransportEpoch> = failure.realtime_transport.clone();
    let rejected =
        failure.status_code == 401 || (failure.status_code == 403 && transport.is_some());
    let session = s.store.session.as_ref()?;
    let trim = |url: &str| url.trim_end_matches('/').to_ascii_lowercase();
    let same = session.user_id == failure.owner_user_id.as_str()
        && session.generation == failure.auth_scope_generation
        && trim(&session.endpoint) == trim(&failure.endpoint);
    (rejected && same).then(|| LoginSessionEnd::Invalidated {
        expected_user_id: session.user_id.clone(),
        expected_auth_scope_generation: failure.auth_scope_generation,
        expected_realtime_transport: transport,
    })
}
