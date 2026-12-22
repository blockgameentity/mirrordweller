//! Saved accounts, the password form, sign out and account switching
//! (`useLoginPageState.ts`, `accountSwitchService.ts`, `authSnapshotService.ts`).

use rune::{TextEdit, Tx};
use vrcx_0_application::auth::{
    LoginSessionEnd, LoginSessionStartInput, SavedAuthSnapshot, SavedCredentialSnapshot,
    SavedCredentialUser,
};

use super::{auto, session, Flow, Prepared};
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

/// `getLoginUserDisplayName`: display name, then username, then id.
pub(super) fn display_name(user: &SavedCredentialUser) -> String {
    [
        user.display_name.as_deref(),
        user.username.as_deref(),
        Some(user.id.as_str()),
    ]
    .into_iter()
    .flatten()
    .map(str::trim)
    .find(|value| !value.is_empty())
    .unwrap_or("account")
    .to_owned()
}

/// The saved accounts, those with a password first.
#[must_use]
pub fn saved_accounts(s: &State) -> &[SavedCredentialSnapshot] {
    s.features
        .login
        .snapshot
        .as_ref()
        .map_or(&[], |snapshot| &snapshot.saved_credentials_list)
}

pub(super) fn find<'a>(s: &'a State, user_id: &str) -> Option<&'a SavedCredentialSnapshot> {
    saved_accounts(s)
        .iter()
        .find(|entry| entry.user.id == user_id)
}

pub(super) fn apply(s: &mut State, snapshot: SavedAuthSnapshot) {
    s.features.login.snapshot = Some(snapshot);
    s.features.login.loading = false;
}

/// Reads the saved accounts again.
pub fn refresh_accounts(s: &mut State, _tx: &mut Tx) {
    s.features.login.loading = true;
    reload(s);
}

pub(super) fn reload(s: &mut State) {
    s.backend.blocking(
        "vrchat_auth_saved_snapshot_get",
        |host| host.saved_auth_snapshot(),
        |s, result, _tx| landed_snapshot(s, result),
    );
}

pub(super) fn landed_snapshot(s: &mut State, result: Result<SavedAuthSnapshot, String>) {
    s.features.login.loading = false;
    let wanted = std::mem::take(&mut s.features.login.auto_wanted);
    match result {
        Ok(snapshot) => {
            apply(s, snapshot);
            if wanted {
                auto::attempt(s);
            }
        }
        Err(error) => {
            s.features.login.error = Some(session::error_message(
                &error,
                &i18n::display("view.auth.toast.failed_to_load_saved_auth_snapshot"),
            ));
        }
    }
}

/// Signs in with a saved password.
pub(super) fn sign_in_saved(s: &mut State, user_id: &str) {
    let Some(entry) = find(s, user_id) else {
        return;
    };
    if !entry.has_login_credentials {
        prepare(s, user_id);
        return;
    }
    let name = display_name(&entry.user);
    session::begin(
        s,
        Flow::Saved {
            user_id: user_id.to_owned(),
            name,
        },
    );
}

/// Opens the form for an account whose password is not saved.
pub(super) fn prepare(s: &mut State, user_id: &str) {
    auto::cancel_countdown(s);
    let Some(entry) = find(s, user_id) else {
        return;
    };
    let username = Some(entry.login_params.username.clone())
        .filter(|value| !value.is_empty())
        .or_else(|| entry.user.username.clone())
        .filter(|value| !value.is_empty());
    let saved = entry.has_login_credentials;
    let login = &mut s.features.login;
    if let Some(username) = username {
        login.form.username = TextEdit::new(username);
    }
    login.form.password = TextEdit::default();
    login.form.username_error = None;
    login.form.password_error = None;
    login.prepared = (!saved).then(|| Prepared {
        user_id: user_id.to_owned(),
        expired: false,
    });
    login.use_form = true;
}

/// Shows the form for an account that is not saved.
pub(super) fn use_other_account(s: &mut State) {
    auto::cancel_countdown(s);
    s.features.login.prepared = None;
    s.features.login.use_form = true;
}

pub(super) fn back_to_accounts(s: &mut State) {
    auto::cancel_countdown(s);
    s.features.login.prepared = None;
    s.features.login.use_form = false;
}

/// Validates the form and signs in with it.
pub(super) fn submit(s: &mut State) {
    if s.features.login.busy() {
        return;
    }
    let form = &mut s.features.login.form;
    form.username_error = form
        .username
        .text
        .trim()
        .is_empty()
        .then(|| i18n::display("view.login.validation.username_required"));
    form.password_error = form
        .password
        .text
        .is_empty()
        .then(|| i18n::display("view.login.validation.password_required"));
    if form.username_error.is_some() || form.password_error.is_some() {
        return;
    }
    let input = LoginSessionStartInput::Basic {
        username: form.username.text.trim().to_owned(),
        password: form.password.text.clone(),
        save_credentials: form.save,
    };
    session::begin(s, Flow::Password(input));
}

/// Starts the QR sign-in.
pub(super) fn start_qr(s: &mut State) {
    if !s.features.login.busy() {
        session::begin(s, Flow::Device);
    }
}

pub(super) fn delete(s: &mut State) {
    let Some(user_id) = s.features.login.delete_target.clone() else {
        return;
    };
    if s.features.login.deleting {
        return;
    }
    s.features.login.deleting = true;
    s.backend.blocking(
        "vrchat_auth_saved_credential_delete",
        move |host| host.delete_saved_credential(user_id),
        |s, result, _tx| {
            s.features.login.deleting = false;
            s.features.login.delete_target = None;
            match result {
                Ok(snapshot) => {
                    apply(s, snapshot);
                    s.ui.toasts
                        .success(i18n::display("message.auth.account_removed"));
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

pub(super) fn clear_password(s: &mut State, user_id: String) {
    s.backend.blocking(
        "vrchat_auth_saved_password_clear",
        move |host| host.clear_saved_password(user_id),
        |s, result, _tx| match result {
            Ok(snapshot) => {
                apply(s, snapshot);
                s.ui.toasts
                    .success(i18n::display("device_login.saved_password.cleared"));
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Asks, then signs out.
pub fn request_sign_out(s: &mut State) {
    s.ui.confirm = Some(Confirm::new(
        i18n::display("app_menu.items.log_out"),
        i18n::display("confirm.logout"),
        i18n::display("app_menu.items.log_out"),
        sign_out,
    ));
}

/// Signs out at once (the lock screen's button).
pub fn sign_out(s: &mut State, _tx: &mut Tx) {
    auto::cancel_countdown(s);
    let name = s
        .store
        .session
        .as_ref()
        .map(|session| session.display_name.clone())
        .unwrap_or_default();
    let attempt = s.features.login.begin();
    reset_window(s);
    s.backend.call(
        "vrchat_auth_session_end",
        |host| async move { host.end_login_session(LoginSessionEnd::Logout).await },
        move |s, result, _tx| signed_out(s, attempt, &name, result),
    );
}

pub(super) fn signed_out(
    s: &mut State,
    attempt: u64,
    name: &str,
    result: Result<Option<SavedAuthSnapshot>, String>,
) {
    if !s.features.login.current(attempt) {
        return;
    }
    match result {
        Ok(Some(snapshot)) => {
            session::idle(s);
            s.features.login.use_form = s.features.login.prepared.is_some();
            apply(s, snapshot);
            if !name.is_empty() {
                s.ui.toasts.success(i18n::display_with(
                    "message.auth.logout_greeting",
                    &[("name", name)],
                ));
            }
            auto::attempt(s);
        }
        Ok(None) => {}
        Err(error) => {
            s.ui.toasts.error(session::error_message(
                &error,
                &i18n::display("app_menu.messages.logout_failed"),
            ));
        }
    }
}

/// Closes whatever belongs to the account being left.
fn reset_window(s: &mut State) {
    s.dialog.close();
    s.ui.open = None;
    s.ui.detail_wide = false;
}

/// Switches to another saved account. Without a saved password the current
/// session is signed out first and the form opens filled in.
pub fn switch_account(s: &mut State, user_id: &str) {
    if user_id.is_empty() || user_id == s.store.me() {
        return;
    }
    let Some(entry) = find(s, user_id) else {
        return;
    };
    if entry.has_login_credentials {
        reset_window(s);
        sign_in_saved(s, user_id);
        return;
    }
    if s.store.session.is_none() {
        prepare(s, user_id);
        return;
    }
    let user_id = user_id.to_owned();
    s.ui.confirm = Some(Confirm::new(
        i18n::display("app_menu.items.log_out"),
        i18n::display("confirm.logout"),
        i18n::display("app_menu.items.log_out"),
        move |s, tx| {
            prepare(s, &user_id);
            sign_out(s, tx);
        },
    ));
}
