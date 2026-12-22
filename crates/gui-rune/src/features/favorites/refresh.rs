//! Asking VRChat for the favorites again.

use serde_json::{json, Map, Value};
use vrcx_0_application_realtime::SocialFavoritesBaselineInput;
use vrcx_0_core::json::RawJson;

use super::model::Meta;
use crate::i18n;
use crate::state::State;
use crate::store::Favorites;

/// Reads VRChat's favorites again, showing only a failure.
pub fn baseline(s: &mut State) {
    run(s, false);
}

/// Reads them again and says so.
pub fn baseline_announced(s: &mut State) {
    run(s, true);
}

fn run(s: &mut State, announce: bool) {
    let Some(session) = &s.store.session else { return };
    if s.features.favorites.refreshing {
        return;
    }
    let roster: Map<String, Value> = s
        .store
        .roster
        .friends
        .keys()
        .map(|id| (id.clone(), json!({ "id": id })))
        .collect();
    let input = SocialFavoritesBaselineInput {
        user_id: session.user_id.clone(),
        endpoint: session.endpoint.clone(),
        current_user_snapshot: RawJson::from(session.user.clone()),
        friend_roster_by_id: RawJson::from(Value::Object(roster)),
    };
    let owner = session.user_id.clone();
    s.features.favorites.refreshing = true;
    s.backend.call(
        "app__social_favorites_baseline",
        move |host| async move {
            let output = host.social().favorites_baseline(input).await;
            let output = output.map_err(|error| error.to_string())?;
            let fresh = output.snapshot.filter(|_| !output.stale);
            fresh
                .map(|snapshot| snapshot.to_value())
                .ok_or_else(|| i18n::display("view.favorite.error.favorites_failed_to_load"))
        },
        move |s, result: Result<Value, String>, tx| {
            s.features.favorites.refreshing = false;
            if s.store.me() != owner.as_str() {
                return;
            }
            match result {
                Ok(snapshot) => {
                    let old = &s.store.favorites;
                    s.store.favorites = Favorites {
                        revision: old.revision + 1,
                        ..Favorites::from_snapshot(&snapshot, old.run_id)
                    };
                    let run_id = s.features.favorites.meta.run_id;
                    s.features.favorites.meta = Meta::read(&snapshot, run_id);
                    if announce {
                        let said = "view.favorite.success.favorites_refreshed";
                        s.ui.toasts.success(i18n::display(said));
                    }
                    super::synced(s, tx);
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}
