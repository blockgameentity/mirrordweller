//! Asking for the rows of the remote tabs.

use rune::Tx;
use serde_json::{Value, json};

use super::host::{body, input, json as to_json, load, pages, say};
use super::lists::{LIMIT, Tab};
use super::load::is_me;
use super::model::{array, text};
use crate::state::State;
use crate::store::Load;

/// Asks again for the rows of a remote tab.
pub(super) fn fetch(s: &mut State, tab: Tab, _tx: &mut Tx) {
    let keep = s.features.profile.lists.get(tab).map(|rows| rows.rows.clone()).unwrap_or_default();
    s.features.profile.lists.set(tab, Load::Loading, keep);
    match tab {
        Tab::Mutual => mutual(s),
        Tab::Groups => groups(s),
        Tab::Worlds => worlds(s),
        Tab::FavoriteWorlds => favorite_worlds(s),
        Tab::Avatars => avatars(s),
        _ => {}
    }
}

fn land(s: &mut State, tab: Tab, result: Result<Vec<Value>, String>) {
    let lists = &mut s.features.profile.lists;
    match result {
        Ok(rows) => lists.set(tab, Load::Ready, rows),
        Err(error) => lists.set(tab, Load::Failed(error), Vec::new()),
    }
}

fn mutual(s: &mut State) {
    let id = s.features.profile.id.clone();
    load(
        s,
        "app__user_mutual_friends_list_get",
        move |host| async move {
            let query = input(json!({ "userId": id }))?;
            let out = to_json(host.local_data().user_mutual_friends_list(query).await)?;
            let persisted = out.get("persisted").and_then(Value::as_bool) == Some(true);
            Ok((array(&out, "rows").to_vec(), persisted))
        },
        |s, result: Result<(Vec<Value>, bool), String>, _tx| {
            if matches!(result, Ok((_, true))) {
                crate::features::people::mutual_backfilled(s);
            }
            land(s, Tab::Mutual, result.map(|(rows, _)| rows));
        },
    );
}

fn groups(s: &mut State) {
    let id = s.features.profile.id.clone();
    load(
        s,
        "app__vrchat_group_user_groups_get",
        move |host| async move {
            let query = input(json!({ "userId": id }))?;
            let out = body(host.groups().user_groups(query).await)?;
            Ok(out.as_array().cloned().unwrap_or_default())
        },
        |s, result, _tx| land(s, Tab::Groups, result),
    );
}

fn worlds(s: &mut State) {
    let (id, me) = (s.features.profile.id.clone(), is_me(s));
    let lists = &s.features.profile.lists;
    let sort = lists.world_sort;
    let order = if lists.world_ascending { "ascending" } else { "descending" };
    load(
        s,
        "app__vrchat_world_list_by_user_get",
        move |host| async move {
            pages(50, LIMIT, |n, offset| {
                let (host, id) = (host.clone(), id.clone());
                async move {
                    let sort = input(json!(sort))?;
                    let order = input(json!(order))?;
                    let status = input(json!(if me { "all" } else { "public" }))?;
                    body(host.worlds().list_by_user(id, n, offset, sort, order, status).await)
                }
            })
            .await
        },
        move |s, result, _tx| {
            // A sort changed while this was on its way asked again.
            let now = &s.features.profile.lists;
            if now.world_sort == sort && now.world_ascending == (order == "ascending") {
                land(s, Tab::Worlds, result);
            }
        },
    );
}

fn favorite_worlds(s: &mut State) {
    let id = s.features.profile.id.clone();
    load(
        s,
        "app__vrchat_favorite_worlds_get",
        move |host| async move {
            let all = pages(50, LIMIT, |n, offset| {
                let (host, id) = (host.clone(), id.clone());
                async move {
                    let remote = host.vrchat_remote();
                    body(remote.favorite_groups(n, offset, id).await)
                }
            })
            .await?;
            let groups: Vec<Value> =
                all.into_iter().filter(|group| text(group, "type") == "world").collect();
            let mut rows = Vec::new();
            for group in &groups {
                let tag = text(group, "name").to_owned();
                // One group that will not load should not hide the others.
                let Ok(found) = pages(300, LIMIT, |n, offset| {
                    let (host, id, tag) = (host.clone(), id.clone(), tag.clone());
                    async move {
                        let remote = host.vrchat_remote();
                        body(remote.favorite_worlds(n, offset, id.clone(), id, tag).await)
                    }
                })
                .await
                else {
                    continue;
                };
                rows.extend(found.into_iter().map(|mut world| {
                    if let Some(world) = world.as_object_mut() {
                        world.insert("$favoriteGroupKey".to_owned(), json!(tag));
                    }
                    world
                }));
            }
            Ok((groups, rows))
        },
        |s, result: Result<(Vec<Value>, Vec<Value>), String>, _tx| match result {
            Ok((groups, rows)) => {
                s.features.profile.lists.favorite_groups = groups;
                land(s, Tab::FavoriteWorlds, Ok(rows));
            }
            Err(error) => land(s, Tab::FavoriteWorlds, Err(error)),
        },
    );
}

/// The release filter only asks for a different list when it is the licensed one.
pub(super) fn set_release(s: &mut State, release: &'static str, tx: &mut Tx) {
    let was = s.features.profile.lists.release;
    s.features.profile.lists.release = release;
    if (was == "licensed") != (release == "licensed") {
        fetch(s, Tab::Avatars, tx);
    }
}

pub(super) fn avatar_sort(s: &State) -> &'static str {
    let chosen = s.features.profile.lists.avatar_sort;
    if !chosen.is_empty() {
        return chosen;
    }
    match s.features.profile.prefs.avatar_sort.as_str() {
        "update" if is_me(s) => "update",
        "createdAt" if is_me(s) => "createdAt",
        _ => "name",
    }
}

fn avatars(s: &mut State) {
    let id = s.features.profile.id.clone();
    if is_me(s) && s.features.profile.lists.release == "licensed" {
        load(
            s,
            "app__vrchat_economy_licensed_avatars_get",
            move |host| async move {
                pages(100, LIMIT, |n, offset| {
                    let host = host.clone();
                    async move {
                        body(host.vrchat_remote().licensed_avatars(n, offset).await)
                    }
                })
                .await
            },
            |s, result, _tx| land(s, Tab::Avatars, result),
        );
        return;
    }
    if is_me(s) {
        let current = s.store.session.as_ref().map(|me| text(&me.user, "currentAvatar").to_owned());
        load(
            s,
            "app__my_avatars_get",
            move |host| async move {
                let query = input(json!({ "currentAvatarId": current.unwrap_or_default() }))?;
                host.avatars().my_avatars(query).await.map_err(say)
            },
            |s, result, _tx| land(s, Tab::Avatars, result),
        );
        return;
    }
    // Other people's avatars are only known to the avatar search provider.
    load(
        s,
        "app__external_api_avatar_search_get",
        move |host| async move { super::provider::search(&host, &id).await },
        |s, result, _tx| land(s, Tab::Avatars, result),
    );
}
