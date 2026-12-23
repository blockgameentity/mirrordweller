//! What the panel does beyond wearing and editing: memo, blocking, the cache.

use rune::{TextEdit, Tx};
use vrcx_0_host_desktop::{asset_bundle_cache, shell_actions};

use super::load;
use crate::features::avatars::answer;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

pub fn copy(s: &mut State, tx: &mut Tx, value: &str, done: &str) {
    tx.copy(value.to_owned());
    s.ui.toasts.success(i18n::display(done));
}

pub fn open_url(s: &mut State, tx: &mut Tx, url: &str) {
    s.ui.open = None;
    if let Err(error) = tx.open_url(url) {
        s.ui.toasts.error(error.to_string());
    }
}

pub fn save_memo(s: &mut State) {
    let view = &s.features.avatarview;
    let (id, generation) = (view.id.clone(), view.generation);
    let memo = view.local.memo.text.clone();
    if memo == view.local.memo_saved {
        return;
    }
    let sent = memo.clone();
    s.backend.blocking(
        "memo_save_avatar",
        move |host| host.local_data().memo_save_avatar(id, sent),
        move |s, result, _| match result {
            Ok(_) => {
                let key = if memo.is_empty() {
                    "dialog.avatar.toast.memo_cleared"
                } else {
                    "dialog.avatar.toast.memo_saved"
                };
                s.ui.toasts.success(i18n::display(key));
                if s.features.avatarview.is(generation) {
                    s.features.avatarview.local.memo_saved = memo;
                }
            }
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("dialog.avatar.toast.failed_to_save_memo")
            )),
        },
    );
}

pub fn revert_memo(s: &mut State) {
    let local = &mut s.features.avatarview.local;
    local.memo = TextEdit::new(local.memo_saved.clone());
}

/// Blocks or unblocks, after asking.
pub fn ask_block(s: &mut State, id: &str, name: &str) {
    s.ui.open = None;
    let blocked = s.features.avatarview.local.blocked;
    let (title, action) = if blocked {
        ("dialog.avatar.modal.unblock_avatar_title", "dialog.avatar.modal.unblock")
    } else {
        ("dialog.avatar.modal.block_avatar_title", "dialog.avatar.modal.block")
    };
    let id = id.to_owned();
    let confirm = Confirm::new(
        i18n::display(title),
        name.to_owned(),
        i18n::display(action),
        move |s, _| block(s, id.clone(), !blocked),
    );
    s.ui.confirm = Some(if blocked { confirm } else { confirm.danger() });
}

fn block(s: &mut State, id: String, on: bool) {
    let generation = s.features.avatarview.generation;
    s.backend.call(
        if on {
            "app__vrchat_avatar_moderation_send"
        } else {
            "app__vrchat_avatar_moderation_delete"
        },
        move |host| async move {
            let avatars = host.avatars();
            let response = if on {
                avatars.send_moderation(id).await
            } else {
                avatars.delete_moderation(id).await
            }
            .map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, result: Result<serde_json::Value, String>, _| match result {
            Ok(_) => {
                s.ui.toasts.success(i18n::display(if on {
                    "message.avatar.blocked"
                } else {
                    "dialog.avatar.toast.avatar_unblocked"
                }));
                if s.features.avatarview.is(generation) {
                    s.features.avatarview.local.blocked = on;
                    load::moderations(s);
                }
            }
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("dialog.avatar.toast.failed_to_update_avatar_moderation")
            )),
        },
    );
}

pub fn open_cache(s: &mut State) {
    s.ui.open = None;
    let Some((_, folder)) = s.features.avatarview.local.cache.clone() else {
        s.ui.toasts.error(i18n::display(
            "dialog.avatar.error.avatar_cache_location_unavailable",
        ));
        return;
    };
    s.backend.blocking(
        "app__open_folder_and_select_item",
        move |_| {
            shell_actions::open_folder_and_select_item(&folder, true)
                .map_err(|error| error.to_string())
        },
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn delete_cache(s: &mut State) {
    s.ui.open = None;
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
        "asset_bundle__delete_cache",
        move |_| {
            asset_bundle_cache::delete_cache(
                &package.file_id,
                package.version,
                &package.variant,
                package.variant_version,
            );
            Ok::<(), String>(())
        },
        move |s, result, _| {
            match result {
                Ok(()) => s
                    .ui
                    .toasts
                    .success(i18n::display("dialog.avatar.success.avatar_cache_deleted")),
                Err(error) => s.ui.toasts.error(error),
            }
            if s.features.avatarview.is(generation) {
                s.features.avatarview.local.cache = None;
                load::cache(s);
            }
        },
    );
}
