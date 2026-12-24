//! Reading before it is asked for: what the pointer rests on, and the pages after
//! signing in. VRChat slows an account down that asks too much, so a hover only
//! counts once the pointer stops, and the pages follow one another.

use std::time::Duration;

use super::slice;
use crate::entitydialog::Kind;
use crate::features::{profile, worldview};
use crate::state::State;

/// Shorter than it takes to press, long enough to pass over a row.
const REST: Duration = Duration::from_millis(120);
/// Wait briefly after sign-in before handing startup scratch memory back to the OS.
const AFTER_START: Duration = Duration::from_secs(5);

/// The pointer entered or left something that opens `id`.
pub fn hovered(s: &mut State, kind: Kind, id: &str, over: bool) {
    let seq = slice::edit_ui(s, |sh| {
        sh.ahead_seq += 1;
        sh.ahead_seq
    });
    if !over {
        return;
    }
    let id = id.to_owned();
    s.backend.call_if(
        "shell_ahead",
        |_host| async {
            tokio::time::sleep(REST).await;
            Ok::<_, String>(())
        },
        move |s, _, _| {
            if slice::read(s, |sh| sh.ahead_seq) != seq {
                return false;
            }
            match kind {
                Kind::User => profile::ahead(s, &id),
                Kind::World => worldview::ahead(s, &id),
                _ => {}
            }
            // Nothing on screen shows what was only read ahead.
            false
        },
    );
}

/// Schedules a post-sign-in memory trim once initial startup settles, without eagerly
/// loading unvisited pages into idle RAM.
pub fn pages(s: &mut State) {
    let account = s.store.me().to_owned();
    s.backend.call_if(
        "shell_ahead",
        move |_host| async move {
            tokio::time::sleep(AFTER_START).await;
            Ok::<_, String>(())
        },
        move |s, _, _| {
            if s.signed_in && s.store.me() == account {
                give_back(s);
            }
            false
        },
    );
}

/// Releases unused SQLite caches and hands freed heap memory back to the system.
pub fn give_back(s: &State) {
    s.backend.blocking_if(
        "memory",
        |host| {
            host.local_data().database().shrink_memory();
            vrcx_0_host_desktop::memory::give_back();
            Ok::<_, String>(())
        },
        |_, _, _| false,
    );
}
