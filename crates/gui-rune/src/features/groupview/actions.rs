//! Everything done to the group as a whole.

use rune::Tx;
use serde_json::{Value, json};

use super::api::{group_call, settle};
use super::model::{Standing, str_of};
use super::editor::{self, Open};
use super::load;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

pub fn copy(s: &mut State, tx: &mut Tx, value: &str) {
    tx.copy(value.to_owned());
    s.ui.toasts.success(i18n::display("common.actions.copied"));
}

pub fn open_link(s: &mut State, tx: &mut Tx, url: &str) {
    if let Err(error) = tx.open_url(url) {
        s.ui.toasts.error(error.to_string());
    }
}

fn here(s: &State) -> (String, u64) {
    (s.features.groupview.id.clone(), s.features.groupview.generation)
}

/// My Groups was read before this change; read it again if it has been read.
fn mine_changed(s: &mut State) {
    if !s.features.groups.mine.owner.is_empty() && s.features.groups.mine.owner == s.store.me() {
        crate::features::groups::mine::load::reload(s);
    }
}

/// What to do after a change: say so, then read the group again.
fn reread(
    id: String,
    generation: u64,
    done: String,
    failed: String,
) -> impl FnOnce(&mut State, Result<Value, String>, &mut Tx) + Send + 'static {
    move |s, result, _| {
        let changed = result.is_ok();
        if settle(s, &id, generation, result, &done, &failed) {
            load::profile(s);
        }
        if changed {
            mine_changed(s);
        }
    }
}

pub fn join(s: &mut State, _: &mut Tx) {
    let (id, generation) = here(s);
    let requested = str_of(&s.features.groupview.profile, "joinState") == "request"
        && Standing::of(&s.features.groupview.profile, s.store.me()).status != "invited";
    let done = i18n::display(if requested {
        "message.group.join_request_sent"
    } else {
        "message.group.joined"
    });
    let failed = i18n::display("dialog.group.toast.failed_to_join_group");
    let input = json!({ "groupId": id });
    group_call!(s, join, input, reread(id, generation, done, failed));
}

pub fn cancel_request(s: &mut State, _: &mut Tx) {
    let (id, generation) = here(s);
    let done = i18n::display("dialog.group.success.group_join_request_cancelled");
    let failed = i18n::display("dialog.group.toast.failed_to_cancel_group_join_request");
    let input = json!({ "groupId": id });
    group_call!(s, cancel_request, input, reread(id, generation, done, failed));
}

pub fn represent(s: &mut State, _: &mut Tx) {
    let (id, generation) = here(s);
    let on = !Standing::of(&s.features.groupview.profile, s.store.me()).representing;
    let done = i18n::display(if on { "dialog.group.toast.group_represented" } else { "dialog.group.toast.group_unrepresented" });
    let failed = i18n::display("dialog.group.toast.failed_to_update_group_representation");
    let input = json!({ "groupId": id, "isRepresenting": on });
    group_call!(s, set_representation, input, reread(id, generation, done, failed));
}

/// `params` of the signed-in user's own membership.
fn set_mine(s: &mut State, params: Value, done: String) {
    let (id, generation) = here(s);
    let failed = i18n::display("dialog.group.toast.failed_to_update_group_member_settings");
    let input = json!({ "groupId": id, "userId": s.store.me(), "params": params });
    group_call!(s, set_member_props, input, reread(id, generation, done, failed));
}

pub fn set_subscribed(s: &mut State, on: bool) {
    let done = i18n::display(if on {
        "dialog.group.label.subscribed_to_announcements"
    } else {
        "dialog.group.members.unsubscribed_announcements"
    });
    set_mine(s, json!({ "isSubscribedToAnnouncements": on }), done);
}

pub fn set_visibility(s: &mut State, visibility: &str) {
    let done = i18n::display("message.group.visibility_updated");
    set_mine(s, json!({ "visibility": visibility }), done);
}

/// The group is gone from the user's side: close it.
fn gone(
    id: String,
    generation: u64,
    done: String,
    failed: String,
) -> impl FnOnce(&mut State, Result<Value, String>, &mut Tx) + Send + 'static {
    move |s, result, _| {
        let changed = result.is_ok();
        if settle(s, &id, generation, result, &done, &failed) {
            crate::shell::close_detail(s);
        }
        if changed {
            mine_changed(s);
        }
    }
}

fn name(s: &State) -> String {
    str_of(&s.features.groupview.profile, "name").to_owned()
}

pub fn leave(s: &mut State, _: &mut Tx) {
    let detail = i18n::display_with("dialog.group.dynamic.leave_value", &[("value", &name(s))]);
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("dialog.group.modal.leave_group"),
            detail,
            i18n::display("dialog.group.modal.leave"),
            |s, _| {
                let (id, generation) = here(s);
                let done = i18n::display("dialog.group.label.group_left");
                let failed = i18n::display("dialog.group.toast.failed_to_leave_group");
                let input = json!({ "groupId": id });
                group_call!(s, leave, input, reread(id, generation, done, failed));
            },
        )
        .danger(),
    );
}

pub fn delete(s: &mut State, _: &mut Tx) {
    let detail = i18n::display_with("dialog.group.dynamic.delete_value", &[("value", &name(s))]);
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("dialog.group.modal.delete_group"),
            detail,
            i18n::t("ui.groupview.delete_group", "Delete group"),
            |s, _| {
                let (id, generation) = here(s);
                let done = i18n::display("dialog.group.toast.group_deleted");
                let failed = i18n::display("dialog.group.toast.failed_to_delete_group");
                let input = json!({ "groupId": id });
                group_call!(s, delete, input, gone(id, generation, done, failed));
            },
        )
        .danger(),
    );
}

pub fn block(s: &mut State, on: bool) {
    let title = if on {
        i18n::t("ui.groupview.block_group", "Block group")
    } else {
        i18n::t("ui.groupview.unblock_group", "Unblock group")
    };
    s.ui.confirm = Some(
        Confirm::new(title.clone(), name(s), title, move |s, _| {
            let (id, generation) = here(s);
            if on {
                let done = i18n::display("dialog.group.toast.group_blocked");
                let failed = i18n::display("dialog.group.toast.failed_to_update_group_block_state");
                let input = json!({ "groupId": id });
                group_call!(s, block, input, reread(id, generation, done, failed));
            } else {
                let done = i18n::display("dialog.group.toast.group_unblocked");
                let failed = i18n::display("dialog.group.toast.failed_to_update_group_block_state");
                let input = json!({ "groupId": id, "userId": s.store.me() });
                group_call!(s, unblock, input, reread(id, generation, done, failed));
            }
        })
        .danger(),
    );
}

pub fn invite_prompt(s: &mut State) {
    editor::open(s, Open::Invite);
}

pub fn invite(s: &mut State, user_id: &str) {
    let user_id = user_id.trim().to_owned();
    if user_id.is_empty() {
        return;
    }
    editor::close(s);
    let (id, _) = here(s);
    let input = json!({ "groupId": id, "userId": user_id });
    group_call!(s, send_invite, input, |s: &mut State, result: Result<Value, String>, _| {
        match result {
            Ok(_) => s.ui.toasts.success(i18n::display("message.invite.sent")),
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::t("ui.groupview.invite_failed", "The invite was not sent")
            )),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_reads_my_groups_again() {
        let mut s = State::default();
        crate::demo::fill(&mut s);
        s.features.groups.mine.owner = s.store.me().to_owned();
        let before = s.backend.calls().len();
        let mut runtime = rune::Runtime::new(s, crate::view, (880.0, 560.0), rune::Env::new(true, 1.0));
        runtime.update(|s, tx| {
            let done = reread("grp_1".to_owned(), 0, String::new(), String::new());
            done(s, Ok(Value::Null), tx);
        });
        assert!(runtime.state.backend.calls()[before..].contains(&"group_user_groups"));
    }
}
