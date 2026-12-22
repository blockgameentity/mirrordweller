//! Removing a forgotten lock by approving a QR code with a phone
//! (`PrivacyLockQrVerification.tsx`).

use std::convert::Infallible;
use std::time::Duration;

use vrcx_0_runtime_host_desktop::{PrivacyLockDeviceStart, PrivacyLockOutcome};

use super::actions::{accept, cleared, outcome_message};
use super::Qr;
use crate::i18n;
use crate::state::State;

pub(super) fn cancel_qr(s: &mut State) {
    let lock = &mut s.features.lock;
    if lock.qr == Qr::Idle {
        return;
    }
    lock.qr = Qr::Idle;
    lock.qr_error = None;
    lock.qr_round += 1;
    if let Some(host) = s.backend.host() {
        host.privacy_lock().cancel_device_verification();
    }
}

/// Asks VRChat for a code to scan, then waits for the approval.
pub(super) fn start_qr(s: &mut State) {
    let lock = &mut s.features.lock;
    lock.qr_round += 1;
    lock.qr = Qr::Starting;
    let round = lock.qr_round;
    s.backend.call(
        "app_privacy_lock_device_verify_start",
        |host| async move {
            Ok::<_, Infallible>(
                host.privacy_lock()
                    .start_device_verification(crate::VERSION)
                    .await,
            )
        },
        move |s, result, _tx| {
            if let Ok(start) = result {
                qr_started(s, round, start);
            }
        },
    );
}

pub(super) fn qr_started(s: &mut State, round: u64, start: PrivacyLockDeviceStart) {
    if s.features.lock.qr_round != round {
        return;
    }
    match start {
        PrivacyLockDeviceStart::Pending {
            attempt_id,
            verification_url,
            expires_at,
        } => {
            s.features.lock.qr = Qr::Waiting {
                url: verification_url,
                expires_at,
            };
            wait(s, round, attempt_id);
            tick(s, round);
        }
        PrivacyLockDeviceStart::Failed { reason } => {
            s.features.lock.qr = Qr::Failed;
            s.features.lock.qr_error = Some(reason);
        }
        PrivacyLockDeviceStart::NoActiveSession => {
            s.features.lock.qr = Qr::Failed;
            s.features.lock.qr_error = Some(i18n::display("privacy_lock.error.no_session"));
        }
    }
}

fn wait(s: &mut State, round: u64, attempt_id: String) {
    s.backend.call(
        "app_privacy_lock_device_verify_wait",
        move |host| async move {
            host.privacy_lock()
                .await_device_verification(&attempt_id)
                .await
        },
        move |s, result, _tx| qr_finished(s, round, result),
    );
}

pub(super) fn qr_finished(s: &mut State, round: u64, result: Result<PrivacyLockOutcome, String>) {
    if s.features.lock.qr_round != round {
        return;
    }
    match result {
        Ok(PrivacyLockOutcome::Cancelled) => {}
        Ok(PrivacyLockOutcome::DeviceCodeExpired) => s.features.lock.qr = Qr::Expired,
        Ok(PrivacyLockOutcome::AccountMismatch) => {
            s.features.lock.qr_error = outcome_message(&PrivacyLockOutcome::AccountMismatch);
            start_qr(s);
        }
        other => match accept(s, other) {
            Ok(()) => {
                s.features.lock.qr = Qr::Idle;
                if s.features.lock.dialog.is_some() {
                    cleared(s);
                }
            }
            Err((_, message)) => {
                s.features.lock.qr = Qr::Failed;
                s.features.lock.qr_error = Some(message);
            }
        },
    }
}

/// Redraws the countdown once a second while a code is shown.
fn tick(s: &mut State, round: u64) {
    s.backend.call(
        "privacy_lock_qr_tick",
        |_host| async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            Ok::<_, Infallible>(())
        },
        move |s, _result, _tx| {
            if s.features.lock.qr_round == round && matches!(s.features.lock.qr, Qr::Waiting { .. })
            {
                tick(s, round);
            }
        },
    );
}
