//! Reading before it is asked for: what the pointer rests on, and the pages after
//! signing in. VRChat slows an account down that asks too much, so a hover only
//! counts once the pointer stops, and the pages follow one another.

use std::time::Duration;

use rune::Tx;

use super::slice;
use crate::entitydialog::Kind;
use crate::features::{FEATURES, favorites, profile, worldview};
use crate::state::{Route, State};

/// Shorter than it takes to press, long enough to pass over a row.
const REST: Duration = Duration::from_millis(120);
/// The first page has the line to itself.
const AFTER_START: Duration = Duration::from_secs(2);
const BETWEEN: Duration = Duration::from_millis(1000);

const PICTURES: usize = 300;

/// The pages people go to, read most first.
const PAGES: [Route; 7] = [
    Route::FavoriteWorlds,
    Route::MyGroups,
    Route::Feed,
    Route::GameLog,
    Route::InstanceHistory,
    Route::FavoriteFriends,
    Route::Notification,
];

/// The pointer entered or left something that opens `id`.
pub fn hovered(s: &mut State, kind: Kind, id: &str, over: bool) {
    let seq = slice::edit(s, |sh| {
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

/// Reads the pages after signing in, so opening one finds it ready.
pub fn pages(s: &mut State) {
    next(s, 0, s.store.me().to_owned(), AFTER_START);
}

/// The pictures those pages open with, to the disk only.
fn pictures(s: &mut State) {
    favorites::ahead(s);
    let worlds = favorites::pictures(s);
    let groups = s.features.groups.mine.groups.iter().map(|group| group.icon_url.as_str());
    for url in worlds.into_iter().chain(groups).take(PICTURES) {
        s.ui.images.fetch_ahead(&s.backend, url);
    }
}

/// Hands freed memory back to the system.
pub fn give_back(s: &State) {
    s.backend.blocking_if(
        "memory",
        |_| {
            vrcx_0_host_desktop::memory::give_back();
            Ok::<_, String>(())
        },
        |_, _, _| false,
    );
}

fn next(s: &mut State, at: usize, account: String, wait: Duration) {
    let Some(route) = PAGES.get(at).copied() else {
        pictures(s);
        // Starting up and reading the pages leaves the most behind.
        return give_back(s);
    };
    s.backend.call_if(
        "shell_ahead",
        move |_host| async move {
            tokio::time::sleep(wait).await;
            Ok::<_, String>(())
        },
        move |s, _, tx: &mut Tx| {
            if !s.signed_in || s.store.me() != account {
                return false;
            }
            if s.visible_route() != route {
                for feature in FEATURES {
                    (feature.opened)(s, route, tx);
                }
            }
            // What the pages before this one have said by now.
            pictures(s);
            next(s, at + 1, account, BETWEEN);
            false
        },
    );
}
