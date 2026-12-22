//! Keeping what a new favorite looks like, so it still has a name and picture
//! when VRChat no longer answers for it.

use serde_json::Value;
use vrcx_0_application::favorites::{FavoriteCacheKind, FavoriteCacheSnapshotInput};
use vrcx_0_core::json::RawJson;
use vrcx_0_runtime_host_desktop::local_data::{AvatarGetInput, WorldGetInput};

use super::host::answer;
use crate::backend::Host;
use crate::favorites::Kind;
use crate::state::State;

async fn fetch(host: &Host, kind: Kind, id: String) -> Result<Option<Value>, String> {
    let data = host.local_data();
    match kind {
        Kind::Friend => Ok(None),
        Kind::World => {
            let input = WorldGetInput { world_id: id, force: false, full: false };
            answer(data.world_get(input).await).map(Some)
        }
        Kind::Avatar => {
            let input = AvatarGetInput { avatar_id: id, full: false, fresh: false };
            data.avatar_get(input)
                .await
                .map(|found| found.map(RawJson::into_value))
                .map_err(|error| error.to_string())
        }
    }
}

pub fn keep(s: &mut State, kind: Kind, id: &str) {
    let cache = match kind {
        Kind::Friend => return,
        Kind::World => FavoriteCacheKind::World,
        Kind::Avatar => FavoriteCacheKind::Avatar,
    };
    let id = id.to_owned();
    s.backend.call(
        "app__favorite_cache_snapshot_persist",
        move |host| async move {
            let Some(entity) = fetch(&host, kind, id.clone()).await? else {
                return Ok(false);
            };
            let input = FavoriteCacheSnapshotInput {
                kind: cache,
                entity: RawJson::from(entity),
                fallback_entity_id: id,
            };
            host.persist_favorite_cache_snapshot(input).await.map_err(|error| error.to_string())
        },
        // The favorite itself is saved; a missing copy of its card is only logged.
        |_, _: Result<bool, String>, _| {},
    );
}
