//! Changes to the account: current icon and banner, deleting, favorites.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use super::load::{self, body, input};
use super::model;
use super::state::{Deleting, Place};
use crate::backend::Host;
use crate::fileutils::extract_file_id;
use crate::gallery::Tab;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

pub const PRINTS: Place = Place::Files(Tab::Prints);

/// The file id of the current banner (gallery) or icon (icons).
pub fn current_id(s: &State, tab: Tab) -> String {
    let field = match tab {
        Tab::Gallery => "/bannerCustomUrl",
        Tab::Icons => "/userIcon",
        Tab::Prints => return String::new(),
    };
    extract_file_id(model::text_at(&s.features.gallery.profile, field))
}

pub fn is_current(s: &State, tab: Tab, id: &str) -> bool {
    !id.is_empty() && current_id(s, tab) == id
}

/// Without VRC+ only icons taken in game can be used.
pub fn is_locked(s: &State, tab: Tab, id: &str) -> bool {
    if super::state::is_vrc_plus(s) || tab == Tab::Prints {
        return false;
    }
    let camera = tab == Tab::Icons
        && s.features.gallery.item(Place::Files(tab), id).is_some_and(|item| {
            item.raw["tags"].as_array().is_some_and(|tags| tags.iter().any(|t| t == "cameraIcon"))
        });
    !camera
}

/// Why a picture may not be deleted, if it may not.
pub fn delete_block(s: &State, tab: Tab, id: &str) -> Option<String> {
    if tab == Tab::Prints {
        s.features.gallery.favorites.ids.iter().any(|f| f == id).then(|| {
            i18n::display("view.tools.gallery_selection.delete_locked_favorite")
        })
    } else {
        is_current(s, tab, id)
            .then(|| i18n::display("view.tools.gallery_selection.delete_locked_in_use"))
    }
}

/// Uses `id` as the banner or icon; an empty id clears it.
pub fn use_picture(s: &mut State, tab: Tab, id: &str) {
    if s.features.gallery.busy || tab == Tab::Prints {
        return;
    }
    let endpoint = s
        .store
        .session
        .as_ref()
        .map(|session| session.endpoint.clone())
        .filter(|endpoint| !endpoint.is_empty())
        .unwrap_or_else(|| "https://api.vrchat.cloud/api/1".to_owned());
    let url = if id.is_empty() { String::new() } else { format!("{endpoint}/file/{id}/1") };
    let params = match tab {
        Tab::Icons => json!({"userIcon": url}),
        _ if url.is_empty() => json!({"bannerType": "avatarBanner"}),
        _ => json!({"bannerType": "customImage", "bannerCustomUrl": url}),
    };
    let done = if tab == Tab::Icons {
        "message.gallery.profile_icon_changed"
    } else {
        "message.gallery.profile_pic_changed"
    };
    s.features.gallery.busy = true;
    s.backend.call(
        "app__vrchat_current_user_profile_update",
        move |host| async move {
            let request = input(json!({"params": params}))?;
            body(host.current_user_mutations().update_profile(request).await).map(drop)
        },
        move |s, result: Result<(), String>, _tx| {
            s.features.gallery.busy = false;
            match result {
                Ok(()) => {
                    s.ui.toasts.success(i18n::display(done));
                    load::profile(s);
                }
                Err(error) => {
                    let title = i18n::display("view.tools.toast.failed_to_update_profile_media");
                    s.ui.toasts.error(format!("{title}: {error}"));
                }
            }
        },
    );
}

async fn delete(host: &Arc<Host>, tab: Tab, id: String) -> Result<(), String> {
    if tab == Tab::Prints {
        body(host.vrchat_remote().delete_print(id.clone()).await)?;
        if let Err(error) = host.media().set_print_favorite(&id, false) {
            tracing::warn!(%error, "could not forget a deleted print favorite");
        }
        Ok(())
    } else {
        body(host.vrchat_remote().delete_media_file(id).await).map(drop)
    }
}

/// Takes `ids` off the shelf at `key`.
fn forget(s: &mut State, key: &str, ids: &[String]) {
    let gallery = &mut s.features.gallery;
    if let Some(shelf) = gallery.shelves.get_mut(key) {
        Arc::make_mut(&mut shelf.items).retain(|item| !ids.contains(&item.id));
        shelf.version += 1;
    }
    for id in ids {
        gallery.selected.remove(id);
    }
}

/// Asks, then deletes one file or print. `value` names the kind.
pub fn confirm_delete(s: &mut State, place: Place, id: String) {
    let (title, tab) = match place {
        Place::Files(Tab::Prints) => (i18n::display("view.tools.modal.delete_print"), Tab::Prints),
        Place::Files(tab) => (
            i18n::display_with("view.tools.modal.delete_value_item", &[("value", tab.key())]),
            tab,
        ),
        Place::Stock(category, _) => (
            i18n::display_with("view.tools.modal.delete_value_item", &[("value", category)]),
            Tab::Gallery,
        ),
    };
    let key = place.key();
    s.ui.confirm = Some(
        Confirm::new(title, id.clone(), i18n::t("common.actions.delete", "Delete"), move |s, _tx| {
            let (id, key) = (id.clone(), key.clone());
            let target = id.clone();
            s.backend.call(
                "app__vrchat_media_file_delete",
                move |host| async move { delete(&host, tab, target).await },
                move |s, result: Result<(), String>, _tx| match result {
                    Ok(()) => {
                        forget(s, &key, std::slice::from_ref(&id));
                        let done = if tab == Tab::Prints {
                            "view.tools.success.print_deleted"
                        } else {
                            "view.tools.success.media_item_deleted"
                        };
                        s.ui.toasts.success(i18n::display(done));
                    }
                    Err(error) => {
                        let title = i18n::display("view.tools.toast.failed_to_delete_media_item");
                        s.ui.toasts.error(format!("{title}: {error}"));
                    }
                },
            );
        })
        .danger(),
    );
}

/// The selected ids that may be deleted, and how many are held back.
pub fn deletable(s: &State, tab: Tab) -> (Vec<String>, usize) {
    let selected = &s.features.gallery.selected;
    let ids: Vec<String> = selected
        .iter()
        .filter(|id| delete_block(s, tab, id).is_none())
        .cloned()
        .collect();
    let held = selected.len() - ids.len();
    (ids, held)
}

pub fn confirm_delete_selected(s: &mut State, tab: Tab) {
    let (ids, held) = deletable(s, tab);
    if ids.is_empty() || s.features.gallery.deleting.is_some() {
        return;
    }
    let count = |key: &str, n: usize| i18n::display_with(key, &[("count", &n.to_string())]);
    let title = count("view.tools.gallery_selection.confirm_delete_title", ids.len());
    let detail = if held > 0 {
        count("view.tools.gallery_selection.confirm_delete_locked", held)
    } else {
        i18n::display("view.favorites.modal.this_action_cannot_be_undone")
    };
    s.ui.confirm = Some(
        Confirm::new(title, detail, i18n::t("common.actions.delete", "Delete"), move |s, _tx| {
            delete_all(s, tab, ids.clone());
        })
        .danger(),
    );
}

fn delete_all(s: &mut State, tab: Tab, ids: Vec<String>) {
    let cancel = Arc::new(AtomicBool::new(false));
    let total = ids.len();
    s.features.gallery.deleting = Some(Deleting { done: 0, total, cancel: Arc::clone(&cancel) });
    let key = Place::Files(tab).key();
    s.backend.call(
        "app__vrchat_media_file_delete",
        move |host| async move {
            let (mut deleted, mut failed, mut reason) = (0usize, 0usize, String::new());
            for id in ids {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let result = delete(&host, tab, id.clone()).await;
                let gone = result.is_ok();
                match result {
                    Ok(()) => deleted += 1,
                    Err(error) => {
                        failed += 1;
                        reason = error;
                    }
                }
                let key = key.clone();
                host.app().update(move |s, _tx| {
                    if gone {
                        forget(s, &key, std::slice::from_ref(&id));
                    }
                    if let Some(progress) = &mut s.features.gallery.deleting {
                        progress.done += 1;
                    }
                });
            }
            let cancelled = cancel.load(Ordering::Relaxed);
            Ok::<_, String>((deleted, failed, reason, cancelled))
        },
        move |s, result, _tx| {
            s.features.gallery.deleting = None;
            let Ok((deleted, failed, reason, cancelled)) = result else { return };
            let n = |value: usize| value.to_string();
            if cancelled {
                s.ui.toasts.info(i18n::display_with(
                    "view.tools.gallery_selection.delete_cancelled_toast",
                    &[("count", &n(deleted))],
                ));
            } else if failed > 0 {
                s.ui.toasts.error(i18n::display_with(
                    "view.tools.gallery_selection.delete_partial_toast",
                    &[("failed", &n(failed)), ("succeeded", &n(deleted)), ("reason", &reason)],
                ));
            } else {
                s.ui.toasts.success(i18n::display_with(
                    "view.tools.gallery_selection.deleted_toast",
                    &[("count", &n(deleted))],
                ));
            }
        },
    );
}

pub fn cancel_delete(s: &mut State) {
    if let Some(progress) = &s.features.gallery.deleting {
        progress.cancel.store(true, Ordering::Relaxed);
    }
}

/// Marks or unmarks prints as favorites, which keeps them from the clean-up.
pub fn set_favorite(s: &mut State, ids: Vec<String>, favorite: bool) {
    if ids.is_empty() {
        return;
    }
    let single = (ids.len() == 1).then(|| ids[0].clone());
    s.backend.blocking(
        "app__print_favorites_set",
        move |host| {
            let value = if ids.len() == 1 {
                let state = host.media().set_print_favorite(&ids[0], favorite);
                serde_json::to_value(state.map_err(|error| error.to_string())?)
            } else {
                let result = host.media().set_print_favorites(&ids, favorite);
                serde_json::to_value(result.map_err(|error| error.to_string())?)
            };
            value.map_err(|error| error.to_string())
        },
        move |s, result: Result<Value, String>, _tx| {
            let value = match result {
                Ok(value) => value,
                Err(error) => return s.ui.toasts.error(error),
            };
            let state = if single.is_some() { &value } else { &value["state"] };
            load::take_favorites(s, state);
            let max = s.features.gallery.favorites.max.to_string();
            match &single {
                Some(id) if favorite && !s.features.gallery.favorites.ids.contains(id) => {
                    s.ui.toasts.info(i18n::display_with(
                        "view.tools.prints_favorites.favorite_limit_toast",
                        &[("max", &max)],
                    ));
                }
                Some(_) => s.ui.toasts.success(i18n::display(if favorite {
                    "view.tools.prints_favorites.favorited_toast"
                } else {
                    "view.tools.prints_favorites.unfavorited_toast"
                })),
                None => {
                    let skipped = value["skipped"].as_u64().unwrap_or(0);
                    let applied = value["applied"].as_u64().unwrap_or(0).to_string();
                    if skipped > 0 {
                        s.ui.toasts.info(i18n::display_with(
                            "view.tools.gallery_selection.favorite_skipped_toast",
                            &[("count", &skipped.to_string()), ("max", &max)],
                        ));
                    } else {
                        let key = if favorite {
                            "view.tools.gallery_selection.favorited_toast"
                        } else {
                            "view.tools.gallery_selection.unfavorited_toast"
                        };
                        s.ui.toasts.success(i18n::display_with(key, &[("count", &applied)]));
                    }
                }
            }
        },
    );
}
