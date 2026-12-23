//! What can be done with the world itself: home, rating, note, links,
//! publishing and the things that delete.

use rune::Tx;
use serde_json::{Value, json};
use vrcx_0_contracts::vrchat_requests::{WorldRatingValue, WorldUpdateRequest};

use super::load;
use super::model::{World, answer};
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

#[must_use]
pub fn can_manage(s: &State) -> bool {
    let wv = &s.features.worldview;
    !s.store.me().is_empty() && wv.world.as_ref().is_some_and(|world| world.author_id == s.store.me())
}

#[must_use]
pub fn is_home(s: &State) -> bool {
    let id = &s.features.worldview.id;
    s.store
        .session
        .as_ref()
        .and_then(|session| session.user.get("homeLocation"))
        .and_then(Value::as_str)
        .is_some_and(|home| home == id)
}

pub fn copy(s: &mut State, tx: &mut Tx, value: &str, done: &str) {
    tx.copy(value.to_owned());
    s.ui.toasts.success(i18n::display(done));
}

pub fn open_url(s: &mut State, tx: &mut Tx, url: &str) {
    if let Err(error) = tx.open_url(url) {
        s.ui.toasts.error(error.to_string());
    }
}

/// Copies the text that opens the world in this app, and counts the share.
pub fn share(s: &mut State, tx: &mut Tx) {
    let Some(world) = s.features.worldview.world.as_ref() else {
        return;
    };
    let url = crate::vrcxdeeplinks::world_deep_link(&world.id);
    let text = i18n::display_with("dialog.world.info.vrcx_share_text", &[("name", &world.name), ("url", &url)]);
    let id = world.id.clone();
    copy(s, tx, &text, "common.actions.copied");
    s.backend.send("app__world_open_register", move |host| async move {
        host.register_world_open_share(id).await;
        Ok::<(), String>(())
    });
}

pub fn save_memo(s: &mut State) {
    let wv = &s.features.worldview;
    let (id, generation) = (wv.id.clone(), wv.generation);
    let memo = wv.personal.memo.text.trim().to_owned();
    if memo == wv.personal.memo_saved {
        return;
    }
    let sent = memo.clone();
    s.backend.blocking(
        "memo_save_world",
        move |host| host.local_data().memo_save_world(id, sent),
        move |s, result, _| match result {
            Ok(_) => {
                let key = if memo.is_empty() {
                    "dialog.world.toast.memo_cleared"
                } else {
                    "dialog.world.toast.memo_saved"
                };
                s.ui.toasts.success(i18n::display(key));
                if s.features.worldview.is(generation) {
                    s.features.worldview.personal.memo_saved = memo;
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Picks `value`, or takes it back when it was already picked.
pub fn rate(s: &mut State, value: WorldRatingValue) {
    let wv = &s.features.worldview;
    let (id, generation) = (wv.id.clone(), wv.generation);
    let same = match value {
        WorldRatingValue::Like => wv.personal.rating == 1,
        WorldRatingValue::Dislike => wv.personal.rating == -1,
    };
    let value = (!same).then_some(value);
    s.backend.call(
        "app__vrchat_world_rating_set",
        move |host| async move { host.worlds().rating_set(id, value).await },
        move |s, result, _| {
            match result.and_then(|r| answer(r.status, &r.data)) {
                Ok(json) => {
                    if s.features.worldview.is(generation) {
                        s.features.worldview.personal.rating = load::rating(&json);
                    }
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Asks, then makes this world my home or takes home back to the default.
pub fn toggle_home(s: &mut State) {
    let reset = is_home(s);
    let wv = &s.features.worldview;
    let home = if reset { String::new() } else { wv.id.clone() };
    let name = wv.world.as_ref().map_or_else(|| wv.id.clone(), |world| world.name.clone());
    let (title, detail, action) = if reset {
        (
            "dialog.world.modal.reset_home_world",
            "dialog.world.action.reset_your_vrchat_home_location",
            "dialog.world.actions.reset_home",
        )
    } else {
        ("dialog.world.modal.make_home_world", "", "dialog.world.actions.make_home")
    };
    let detail = if detail.is_empty() { name } else { i18n::display(detail) };
    s.ui.confirm = Some(Confirm::new(i18n::display(title), detail, i18n::display(action), move |s, _| {
        set_home(s, home.clone());
    }));
}

fn set_home(s: &mut State, home: String) {
    let reset = home.is_empty();
    s.backend.call(
        "app__vrchat_current_user_update",
        move |host| async move {
            let input = serde_json::from_value(json!({ "params": { "homeLocation": home } }))
                .map_err(|e| e.to_string())?;
            let response = host.current_user_mutations().update_user(input).await.map_err(|e| e.to_string())?;
            answer(response.status, &response.data)?;
            if let Err(error) = host.refresh_current_user().await {
                tracing::warn!(%error, "could not refresh the current user");
            }
            Ok::<String, String>(home)
        },
        move |s, result, _| match result {
            Ok(home) => {
                if let Some(user) = s.store.session.as_mut().and_then(|it| it.user.as_object_mut()) {
                    user.insert("homeLocation".into(), home.into());
                }
                let key = if reset { "dialog.world.toast.home_world_reset" } else { "message.world.home_updated" };
                s.ui.toasts.success(i18n::display(key));
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

/// Sends one change to the world and shows what VRChat now says of it.
pub fn save_world(s: &mut State, request: WorldUpdateRequest, done: &'static str) {
    let generation = s.features.worldview.generation;
    let id = request.id.clone();
    s.backend.call(
        "app__vrchat_world_save",
        move |host| async move { host.worlds().save(id, request).await },
        move |s, result, _| landed(s, generation, result.and_then(|r| answer(r.status, &r.data)), done),
    );
}

fn landed(s: &mut State, generation: u64, result: Result<Value, String>, done: &str) {
    match result {
        Ok(json) => {
            s.ui.toasts.success(i18n::display(done));
            if s.features.worldview.is(generation) {
                if let Some(world) = World::parse(json).filter(|world| !world.name.is_empty()) {
                    s.features.worldview.world = Some(world);
                }
                load::refresh(s);
            }
        }
        Err(error) => s.ui.toasts.error(error),
    }
}

fn name(s: &State) -> String {
    let wv = &s.features.worldview;
    wv.world.as_ref().map_or_else(|| wv.id.clone(), |world| world.name.clone())
}

pub fn ask_publish(s: &mut State, publish: bool) {
    let (title, action) = if publish {
        ("dialog.world.modal.publish_world", "dialog.world.actions.publish")
    } else {
        ("dialog.world.modal.unpublish_world", "dialog.world.actions.unpublish")
    };
    let confirm = Confirm::new(i18n::display(title), name(s), i18n::display(action), move |s, _| {
        let wv = &s.features.worldview;
        let (id, generation) = (wv.id.clone(), wv.generation);
        let done = if publish {
            "dialog.world.toast.world_published"
        } else {
            "dialog.world.toast.world_unpublished"
        };
        s.backend.call(
            if publish { "app__vrchat_world_publish" } else { "app__vrchat_world_unpublish" },
            move |host| async move {
                if publish {
                    host.worlds().publish(id).await
                } else {
                    host.worlds().unpublish(id).await
                }
            },
            move |s, result, _| landed(s, generation, result.and_then(|r| answer(r.status, &r.data)), done),
        );
    });
    s.ui.confirm = Some(if publish { confirm } else { confirm.danger() });
}

pub fn ask_delete_persistent_data(s: &mut State) {
    let confirm = Confirm::new(
        i18n::display("dialog.world.modal.delete_persistent_data"),
        name(s),
        i18n::display("common.actions.delete"),
        |s, _| {
            let wv = &s.features.worldview;
            let (id, generation) = (wv.id.clone(), wv.generation);
            let me = s.store.me().to_owned();
            s.backend.call(
                "app__vrchat_world_persistent_data_delete",
                move |host| async move { host.worlds().persistent_data_delete(me, id).await },
                move |s, result, _| match result.and_then(|r| answer(r.status, &r.data)) {
                    Ok(_) => {
                        s.ui.toasts.success(i18n::display("dialog.world.success.world_persistent_data_deleted"));
                        if s.features.worldview.is(generation) {
                            s.features.worldview.personal.persist = false;
                        }
                    }
                    Err(error) => s.ui.toasts.error(error),
                },
            );
        },
    );
    s.ui.confirm = Some(confirm.danger());
}

pub fn ask_delete(s: &mut State) {
    let confirm = Confirm::new(
        i18n::display("dialog.world.modal.delete_world"),
        name(s),
        i18n::display("common.actions.delete"),
        |s, _| {
            let wv = &s.features.worldview;
            let (id, generation) = (wv.id.clone(), wv.generation);
            s.backend.call(
                "app__vrchat_world_delete",
                move |host| async move { host.worlds().delete(id).await },
                move |s, result, _| match result.and_then(|r| answer(r.status, &r.data)) {
                    Ok(_) => {
                        s.ui.toasts.success(i18n::display("dialog.world.success.world_deleted"));
                        if s.features.worldview.is(generation) {
                            crate::shell::close_detail(s);
                        }
                    }
                    Err(error) => s.ui.toasts.error(error),
                },
            );
        },
    );
    s.ui.confirm = Some(confirm.danger());
}
