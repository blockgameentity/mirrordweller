//! When the upgrade dialog appears, how long it stays and when it names the
//! stage, so a quick upgrade does not flash.

use std::time::{Duration, Instant};

use rune::Tx;
use serde_json::Value;

use super::database::{self, Phase};
use crate::state::State;

pub(super) const OPEN_DELAY: Duration = Duration::from_millis(400);
pub(super) const MIN_VISIBLE: Duration = Duration::from_millis(600);
const STAGE_REVEAL: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Default)]
pub(super) struct Timing {
    run: u64,
    /// Since when the dialog has been on screen.
    pub shown: Option<Instant>,
    /// The upgrade has run long enough to say what it is doing.
    pub detail: bool,
}

fn after(s: &mut State, delay: Duration, then: impl FnOnce(&mut State, &mut Tx) + Send + 'static) {
    s.backend.call(
        "maintenance_upgrade_timer",
        move |_host| async move {
            tokio::time::sleep(delay).await;
            Ok::<_, String>(())
        },
        |s, _result, tx| then(s, tx),
    );
}

fn running(s: &State, run: u64) -> bool {
    let database = &s.features.maintenance.database;
    database.timing.run == run && database.phase == Phase::Running(true)
}

/// A run began; `show` when it is worth a dialog.
pub(super) fn started(s: &mut State, show: bool) {
    let timing = &mut s.features.maintenance.database.timing;
    timing.run += 1;
    timing.detail = false;
    let run = timing.run;
    // A dialog already up stays up through a retry.
    if !show {
        timing.shown = None;
        return;
    }
    if timing.shown.is_none() {
        after(s, OPEN_DELAY, move |s, _tx| appear(s, run));
    }
    after(s, STAGE_REVEAL, move |s, _tx| reveal(s, run));
}

pub(super) fn appear(s: &mut State, run: u64) {
    if running(s, run) {
        s.features.maintenance.database.timing.shown = Some(Instant::now());
    }
}

pub(super) fn reveal(s: &mut State, run: u64) {
    if running(s, run) {
        s.features.maintenance.database.timing.detail = true;
    }
}

/// How much longer a dialog shown at `shown` has to stay.
pub(super) fn remaining(shown: Option<Instant>, now: Instant) -> Option<Duration> {
    let visible = now.saturating_duration_since(shown?);
    MIN_VISIBLE.checked_sub(visible).filter(|left| !left.is_zero())
}

/// Applies the outcome once the dialog has been readable.
pub(super) fn settle(s: &mut State, outcome: Value, tx: &mut Tx) {
    match remaining(s.features.maintenance.database.timing.shown, Instant::now()) {
        Some(left) => after(s, left, move |s, tx| database::finished(s, &outcome, tx)),
        None => database::finished(s, &outcome, tx),
    }
}
