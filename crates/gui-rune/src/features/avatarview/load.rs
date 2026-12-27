//! Fetching the avatar and what this computer knows about it.

use std::time::Instant;

use rune::{TextEdit, Tx};
use serde_json::Value;
use vrcx_0_application::favorites::{FavoriteCacheKind, FavoriteCacheSnapshotInput};
use vrcx_0_host_desktop::asset_bundle_cache;
use vrcx_0_runtime_host_desktop::local_data::AvatarGetInput;

use super::model::{Avatar, field};
use crate::features::avatars::{Tag, local_tags};
use crate::state::State;
use crate::store::{Load, Shelf, SETTLED};

/// What this computer and this account know about the avatar.
#[derive(Debug, Clone, Default)]
pub struct Local {
    pub memo: TextEdit,
    pub memo_saved: String,
    /// Milliseconds worn, not counting the present wear.
    pub time_spent: i64,
    pub blocked: bool,
    /// Listing and product IDs I have bought.
    pub owned: std::collections::BTreeSet<String>,
    pub sdk: String,
    /// Bytes and folder of the cached download.
    pub cache: Option<(u64, String)>,
    /// Why the last refresh failed, while an older copy is shown.
    pub error: String,
}

/// Shows the avatar `id`; the same one again is left alone.
pub fn open(s: &mut State, id: &str) {
    let view = &mut s.features.avatarview;
    if view.id == id && !matches!(view.load, Load::Idle | Load::Failed(_)) {
        return;
    }
    let (tab, generation) = (view.tab, view.generation + 1);
    let mut kept = put_away(std::mem::take(view));
    if let Some((slice, at, fresh)) = kept.take(id) {
        *view = super::Slice { generation, tab, kept, read: Some(at), ..slice };
        if !fresh {
            view.read = Some(Instant::now());
            fetch(s, false, false);
            moderations(s);
            personal(s);
            sdk(s);
        } else if tab == super::Tab::Gallery {
            super::gallery::ensure(s);
        }
        return;
    }
    *view = super::Slice {
        kept,
        read: Some(Instant::now()),
        id: id.to_owned(),
        generation,
        load: Load::Loading,
        tab,
        ..Default::default()
    };
    fetch(s, false, false);
    moderations(s);
    personal(s);
    sdk(s);
}

/// Keeps what was read of the avatar for coming back to it.
fn put_away(old: super::Slice) -> Shelf<super::Slice> {
    let super::Slice { id, load, avatar, local, performance, mut gallery, read, mut kept, .. } = old;
    if load == Load::Ready && avatar.is_some() {
        if gallery.load != Load::Ready || gallery.busy {
            gallery = Default::default();
        }
        let at = read.unwrap_or_else(Instant::now);
        let slice = super::Slice { id: id.clone(), load, avatar, local, performance, gallery, ..Default::default() };
        kept.put(&id, at, at.elapsed() > SETTLED, slice);
    }
    kept
}

pub fn reload(s: &mut State) {
    s.features.avatarview.load = Load::Loading;
    fetch(s, false, false);
}

/// The More menu's refresh: VRChat only, and says so.
pub fn refresh(s: &mut State, _: &mut Tx) {
    s.ui.open = None;
    fetch(s, true, true);
}

/// Reads the profile, falling back to the cached copy when VRChat fails.
pub fn fetch(s: &mut State, fresh: bool, say: bool) {
    let view = &s.features.avatarview;
    let (id, generation) = (view.id.clone(), view.generation);
    s.backend.call(
        "app__avatar_profile_get",
        move |host| async move {
            let input = |full, fresh| AvatarGetInput {
                avatar_id: id.clone(),
                full,
                fresh,
            };
            let local = host.local_data();
            let (found, error) = match local.avatar_get(input(true, fresh)).await {
                Ok(found) => (found, String::new()),
                Err(error) => {
                    let message = error.to_string();
                    let cached = local.avatar_get(input(false, false)).await.ok().flatten();
                    (cached, message)
                }
            };
            match found {
                Some(found) => {
                    let value = serde_json::to_value(found).map_err(|it| it.to_string())?;
                    Ok((value, error))
                }
                None => Err(error),
            }
        },
        move |s, result: Result<(Value, String), String>, _| {
            if !s.features.avatarview.is(generation) {
                return;
            }
            let found = result.and_then(|(value, error)| {
                Avatar::parse(value)
                    .map(|avatar| (avatar, error.clone()))
                    .ok_or(error)
            });
            match found {
                Ok((avatar, error)) => loaded(s, avatar, error, say),
                Err(error) if s.features.avatarview.avatar.is_some() => {
                    s.features.avatarview.load = Load::Ready;
                    s.features.avatarview.local.error.clone_from(&error);
                    s.ui.toasts.error(error);
                }
                Err(error) => s.features.avatarview.load = Load::Failed(error),
            }
        },
    );
}

pub(super) fn loaded(s: &mut State, mut avatar: Avatar, error: String, say: bool) {
    let view = &mut s.features.avatarview;
    // My own tags and time are read separately; a refetch must not drop them.
    if let Some(old) = &view.avatar {
        if avatar.row.tags.is_empty() {
            avatar.row.tags.clone_from(&old.row.tags);
        }
    }
    view.load = Load::Ready;
    view.local.error = error;
    if let Some(active) = s.dialog.active.as_mut() {
        if active.entity_id == avatar.row.id && !avatar.row.name.is_empty() {
            active.title.clone_from(&avatar.row.name);
        }
    }
    let ok = view.local.error.is_empty();
    let snapshot = is_favorite(s, &avatar.row.id).then(|| avatar.raw.clone());
    s.features.avatarview.avatar = Some(avatar);
    if let Some(entity) = snapshot {
        keep(s, entity);
    }
    if say && ok {
        s.ui.toasts
            .success(crate::i18n::display("dialog.avatar.success.avatar_refreshed"));
    }
    if let Some(it) = &s.features.avatarview.avatar {
        let (id, name, raw) = (it.row.id.clone(), it.row.name.clone(), it.raw.clone());
        crate::store::history::details(s, crate::entitydialog::Kind::Avatar, &id, &name, &raw);
    }
    tags(s);
    super::performance::load(s);
    cache(s);
    let listed = s.features.avatarview.avatar.as_ref().is_some_and(|it| !it.listings().is_empty());
    if listed {
        super::market::load(s, 0);
    }
    if s.features.avatarview.tab == super::Tab::Gallery {
        super::gallery::ensure(s);
    }
}

fn tags(s: &mut State) {
    let view = &s.features.avatarview;
    let (id, generation) = (view.id.clone(), view.generation);
    s.backend.blocking(
        "app__avatar_tags_get",
        move |host| {
            let tags = host.local_data().avatar_tags_get(id).map_err(|error| error.to_string())?;
            serde_json::to_value(tags).map_err(|error| error.to_string())
        },
        move |s, result: Result<Value, String>, _| {
            let Ok(found) = result else {
                return;
            };
            if !s.features.avatarview.is(generation) {
                return;
            }
            if let Some(avatar) = &mut s.features.avatarview.avatar {
                let tags: Vec<Tag> = local_tags(Some(&found));
                avatar.row.tags = tags;
            }
        },
    );
}

fn personal(s: &mut State) {
    let view = &s.features.avatarview;
    let (id, generation) = (view.id.clone(), view.generation);
    let memo_id = id.clone();
    s.backend.blocking(
        "memo_get_avatar",
        move |host| host.local_data().memo_get_avatar(memo_id),
        move |s, result, _| {
            if !s.features.avatarview.is(generation) {
                return;
            }
            let memo = result.ok().flatten().map(|memo| memo.memo).unwrap_or_default();
            s.features.avatarview.local.memo = TextEdit::new(memo.clone());
            s.features.avatarview.local.memo_saved = memo;
        },
    );
    let me = s.store.me().to_owned();
    s.backend.blocking(
        "app__avatar_time_spent_get",
        move |host| host.local_data().avatar_time_spent_get(me, id),
        move |s, result, _| {
            if let Ok(found) = result {
                if s.features.avatarview.is(generation) {
                    s.features.avatarview.local.time_spent = found.time_spent;
                }
            }
        },
    );
}

/// Whether I have this avatar blocked.
pub fn moderations(s: &mut State) {
    let view = &s.features.avatarview;
    let (id, generation) = (view.id.clone(), view.generation);
    s.backend.call(
        "app__vrchat_avatar_moderations_get",
        |host| async move { host.avatars().moderations().await },
        move |s, result, _| {
            let Ok(response) = result else {
                return;
            };
            if !s.features.avatarview.is(generation) {
                return;
            }
            s.features.avatarview.local.blocked = blocks(&response.data, &id);
        },
    );
}

#[must_use]
pub fn blocks(json: &str, id: &str) -> bool {
    serde_json::from_str::<Vec<Value>>(json)
        .unwrap_or_default()
        .iter()
        .any(|it| {
            field(it, "targetAvatarId") == id && field(it, "avatarModerationType") == "block"
        })
}

fn sdk(s: &mut State) {
    let generation = s.features.avatarview.generation;
    s.backend.call(
        "app__vrchat_config_get",
        |host| async move { host.vrchat_config().get().await },
        move |s, result, _| {
            let Ok(response) = result else {
                return;
            };
            if !s.features.avatarview.is(generation) {
                return;
            }
            let json: Value = serde_json::from_str(&response.data).unwrap_or_default();
            let sdk = field(&json, "sdkUnityVersion").to_owned();
            if !sdk.is_empty() && sdk != s.features.avatarview.local.sdk {
                s.features.avatarview.local.sdk = sdk;
                if s.features.avatarview.avatar.is_some() {
                    super::performance::load(s);
                    cache(s);
                }
            }
        },
    );
}

/// Whether VRChat has this avatar downloaded.
pub fn cache(s: &mut State) {
    let view = &s.features.avatarview;
    let generation = view.generation;
    let Some(package) = view
        .avatar
        .as_ref()
        .and_then(|avatar| avatar.cache_package(&view.local.sdk))
    else {
        return;
    };
    s.backend.blocking(
        "asset_bundle__check_vrchat_cache",
        move |_| {
            let found = asset_bundle_cache::check_vrchat_cache(
                &package.file_id,
                package.version,
                &package.variant,
                package.variant_version,
            );
            serde_json::to_value(found).map_err(|error| error.to_string())
        },
        move |s, result: Result<Value, String>, _| {
            if !s.features.avatarview.is(generation) {
                return;
            }
            s.features.avatarview.local.cache = result.ok().and_then(|found| {
                let folder = field(&found, "Item3").to_owned();
                let size = found.get("Item1").and_then(Value::as_i64).unwrap_or(-1);
                (!folder.is_empty()).then(|| (u64::try_from(size).unwrap_or(0), folder))
            });
        },
    );
}

pub fn is_favorite(s: &State, id: &str) -> bool {
    let favorites = &s.store.favorites;
    favorites.avatar_ids.iter().any(|it| it == id)
        || favorites
            .local_avatars
            .values()
            .any(|ids| ids.iter().any(|it| it == id))
}

/// Keeps a favorite's details for when VRChat loses it.
fn keep(s: &mut State, entity: Value) {
    let fallback_entity_id = s.features.avatarview.id.clone();
    s.backend.call(
        "app__favorite_cache_snapshot",
        move |host| async move {
            let input = FavoriteCacheSnapshotInput {
                kind: FavoriteCacheKind::Avatar,
                entity: entity.into(),
                fallback_entity_id,
            };
            host.persist_favorite_cache_snapshot(input).await
        },
        |_, _, _| {},
    );
}

