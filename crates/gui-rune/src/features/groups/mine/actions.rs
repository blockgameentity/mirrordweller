//! What can be done to your own memberships.

use rune::Tx;
use serde_json::{Value, json};

use super::{GroupRow, load};
use crate::features::groups::host::{self, group_call};
use crate::features::groups::widgets::counted;
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

/// How many group names a confirmation spells out.
const CONFIRM_NAMES: usize = 8;

fn names(targets: &[GroupRow]) -> String {
    let mut shown: Vec<&str> = targets.iter().take(CONFIRM_NAMES).map(GroupRow::title).collect();
    let more;
    if targets.len() > CONFIRM_NAMES {
        more = format!("+{}", targets.len() - CONFIRM_NAMES);
        shown.push(&more);
    }
    shown.join(", ")
}

/// What a finished batch says: the dictionary's key, ours, and the English forms.
type Done = [&'static str; 4];
const LEFT: Done =
    ["view.my_groups.leave_completed", "ui.groups.left", "Left {count} group.", "Left {count} groups."];
const CHANGED: Done = [
    "view.my_groups.visibility_completed",
    "ui.groups.visibility_changed",
    "Visibility updated for {count} group.",
    "Visibility updated for {count} groups.",
];

/// Asks before leaving. Groups you own cannot be left.
pub fn leave(s: &mut State, targets: Vec<GroupRow>) {
    let me = s.store.me().to_owned();
    let targets: Vec<GroupRow> = targets.into_iter().filter(|group| !group.owned_by(&me)).collect();
    if targets.is_empty() || s.features.groups.mine.progress.is_some() {
        return;
    }
    let title = counted("view.my_groups.confirm_leave_title", "ui.groups.confirm_leave", targets.len(), "Leave {count} group?", "Leave {count} groups?");
    let detail = format!(
        "{}\n{}",
        names(&targets),
        i18n::display("view.my_groups.confirm_leave_warning")
    );
    let button = i18n::display("view.my_groups.leave");
    s.ui.confirm = Some(
        Confirm::new(title, detail, button, move |s: &mut State, _| {
            run(s, json!({ "type": "leave" }), targets.clone(), LEFT);
        })
        .danger(),
    );
}

pub fn set_visibility(s: &mut State, targets: Vec<GroupRow>, visibility: &str) {
    let action = json!({ "type": "setVisibility", "visibility": visibility });
    run(s, action, targets, CHANGED);
}

fn run(s: &mut State, action: Value, targets: Vec<GroupRow>, done: Done) {
    let Some(session) = s.store.session.clone() else {
        return;
    };
    let mine = &mut s.features.groups.mine;
    if targets.is_empty() || mine.progress.is_some() {
        return;
    }
    mine.progress = Some((0, u32::try_from(targets.len()).unwrap_or(u32::MAX)));
    let owner = mine.owner.clone();
    let ids: Vec<&str> = targets.iter().map(|group| group.id.as_str()).collect();
    let input = json!({
        "expectedOwnerUserId": session.user_id,
        "expectedEndpoint": session.endpoint,
        "action": action,
        "groupIds": ids,
    });
    s.backend.call(
        "app__group_membership_batch",
        move |host| async move {
            let output = host
                .run_group_membership_batch(host::input(input)?)
                .await
                .map_err(|error| error.to_string())?;
            serde_json::to_value(output).map_err(|error| error.to_string())
        },
        move |s, result: Result<Value, String>, _| {
            if s.features.groups.mine.owner == owner {
                finished(s, &targets, done, result);
            }
        },
    );
}

fn finished(s: &mut State, targets: &[GroupRow], done: Done, result: Result<Value, String>) {
    s.features.groups.mine.progress = None;
    match result {
        Ok(output) => {
            for item in output["items"].as_array().into_iter().flatten() {
                if item["state"] == "applied" {
                    continue;
                }
                let id = host::str_of(item, "groupId");
                let name = targets.iter().find(|group| group.id == id).map_or(id, GroupRow::title);
                let mut message = host::str_of(item, "message").to_owned();
                if message.is_empty() {
                    message = i18n::display("view.my_groups.batch_item_failed");
                }
                s.ui.toasts.error(format!("{name}: {message}"));
            }
            let count = output["succeeded"].as_u64().unwrap_or(0);
            if count > 0 {
                let [known, key, one, other] = done;
                let count = usize::try_from(count).unwrap_or(usize::MAX);
                s.ui.toasts.success(counted(known, key, count, one, other));
            }
        }
        Err(error) => s.ui.toasts.error(format!(
            "{}: {error}",
            i18n::display("view.my_groups.batch_failed")
        )),
    }
    s.features.groups.mine.selected.clear();
    load::reload(s);
}

/// The host's report on a running batch.
pub fn progress(s: &mut State, payload: &Value) {
    let Some(session) = &s.store.session else {
        return;
    };
    if host::str_of(payload, "ownerUserId") != session.user_id
        || host::str_of(payload, "endpoint") != session.endpoint
    {
        return;
    }
    let number = |key: &str| payload[key].as_u64().and_then(|it| u32::try_from(it).ok());
    let running = s.features.groups.mine.progress.is_some();
    if let (true, Some(done), Some(total)) = (running, number("completed"), number("total")) {
        s.features.groups.mine.progress = Some((done, total));
    }
}

pub fn represent(s: &mut State, group_id: &str, on: bool) {
    if !s.features.groups.mine.busy_row.is_empty() {
        return;
    }
    s.features.groups.mine.busy_row = group_id.to_owned();
    let input = json!({ "groupId": group_id, "isRepresenting": on });
    group_call!(s, set_representation, input, move |s, result: Result<Value, String>, _| {
        s.features.groups.mine.busy_row.clear();
        match result {
            Ok(_) => {
                let key = if on { "dialog.group.toast.group_represented" } else { "dialog.group.toast.group_unrepresented" };
                s.ui.toasts.success(i18n::display(key));
                load::reload(s);
            }
            Err(error) => s.ui.toasts.error(format!(
                "{}: {error}",
                i18n::display("dialog.group.toast.failed_to_update_group_representation")
            )),
        }
    });
}

/// The answers to an invitation, a request or a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Accept,
    Decline,
    Withdraw,
    Block,
    Unblock,
}

/// Blocking asks first.
pub fn answer(s: &mut State, group: &GroupRow, answer: Answer, _tx: &mut Tx) {
    if answer != Answer::Block {
        send(s, group.clone(), answer);
        return;
    }
    let title = i18n::display("view.my_groups.confirm_block_title");
    let button = i18n::display("view.my_groups.block");
    let group = group.clone();
    s.ui.confirm = Some(
        Confirm::new(title, group.title().to_owned(), button, move |s: &mut State, _| {
            send(s, group.clone(), Answer::Block);
        })
        .danger(),
    );
}

fn send(s: &mut State, group: GroupRow, answer: Answer) {
    if !s.features.groups.mine.busy_row.is_empty() {
        return;
    }
    let id = group.id.clone();
    s.features.groups.mine.busy_row = id.clone();
    let owner = s.features.groups.mine.owner.clone();
    let by_group = json!({ "groupId": id });
    let by_user = json!({ "groupId": id, "userId": s.store.me() });
    let land = move |s: &mut State, result: Result<Value, String>, _: &mut Tx| {
        if s.features.groups.mine.owner == owner {
            answered(s, group, answer, result);
        }
    };
    match answer {
        Answer::Accept => group_call!(s, join, by_group, land),
        Answer::Decline => group_call!(s, decline_invite, by_user, land),
        Answer::Withdraw => group_call!(s, cancel_request, by_group, land),
        Answer::Block => group_call!(s, block, by_group, land),
        Answer::Unblock => group_call!(s, unblock, by_user, land),
    }
}

fn answered(s: &mut State, group: GroupRow, answer: Answer, result: Result<Value, String>) {
    let mine = &mut s.features.groups.mine;
    mine.busy_row.clear();
    if let Err(error) = result {
        s.ui.toasts.error(format!(
            "{}: {error}",
            i18n::display("view.my_groups.membership_action_failed")
        ));
        return;
    }
    match answer {
        Answer::Accept | Answer::Decline => mine.invited.retain(|it| it.id != group.id),
        Answer::Withdraw => mine.requested.retain(|it| it.id != group.id),
        Answer::Unblock => mine.blocked.retain(|it| it.id != group.id),
        Answer::Block => {
            mine.invited.retain(|it| it.id != group.id);
            mine.requested.retain(|it| it.id != group.id);
            mine.blocked.retain(|it| it.id != group.id);
            mine.blocked.insert(0, group);
        }
    }
    if answer == Answer::Accept {
        s.ui.toasts.success(i18n::display("view.my_groups.invite_accepted"));
        load::reload(s);
    }
}
