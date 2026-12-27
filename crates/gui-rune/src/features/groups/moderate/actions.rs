//! The action on one row, and on the selected members or bans.

use serde_json::{Value, json};

use super::{Tab, load, record};
use crate::features::groups::host::{self, group_call, str_of};
use crate::i18n;
use crate::state::State;
use crate::ui::{Confirm, icons};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAction {
    Kick,
    Ban,
    Unban,
    DeleteInvite,
    Accept,
    Reject,
    Block,
    Unblock,
}

impl RowAction {
    #[must_use]
    pub fn of(tab: Tab) -> &'static [RowAction] {
        match tab {
            Tab::Members => &[Self::Kick, Self::Ban],
            Tab::Bans => &[Self::Unban],
            Tab::Invites => &[Self::DeleteInvite],
            Tab::Requests => &[Self::Accept, Self::Reject, Self::Block],
            Tab::Blocked => &[Self::Unblock],
            Tab::Logs => &[],
        }
    }

    #[must_use]
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Kick => "dialog.group_member_moderation.kick",
            Self::Ban => "dialog.group_member_moderation.ban",
            Self::Unban => "dialog.group_member_moderation.unban",
            Self::DeleteInvite | Self::Unblock => "dialog.group_member_moderation.delete",
            Self::Accept => "dialog.group_member_moderation.accept",
            Self::Reject => "dialog.group_member_moderation.reject",
            Self::Block => "dialog.group_member_moderation.block",
        }
    }

    #[must_use]
    pub fn danger(self) -> bool {
        matches!(self, Self::Kick | Self::Ban | Self::Block)
    }

    /// What the action looks like in a row. An answer somebody waits for is a word instead:
    /// one word a row is easy to read, two red ones in every row are not.
    #[must_use]
    pub fn icon(self) -> Option<&'static rune::Icon> {
        match self {
            Self::Kick => Some(&icons::USER_MINUS),
            Self::Ban | Self::Block => Some(&icons::BAN),
            Self::DeleteInvite | Self::Reject => Some(&icons::X),
            Self::Accept | Self::Unban | Self::Unblock => None,
        }
    }

    /// The permission the action needs.
    #[must_use]
    pub fn permission(self) -> &'static str {
        match self {
            Self::Kick => "group-members-remove",
            Self::Ban | Self::Unban | Self::Unblock => "group-bans-manage",
            Self::DeleteInvite => "group-invites-manage",
            Self::Accept | Self::Reject | Self::Block => "group-members-manage",
        }
    }
}

/// Asks first.
pub fn ask(s: &mut State, action: RowAction, row: &Value) {
    let user = record::user_id(row).to_owned();
    if user.is_empty() {
        return;
    }
    let name = record::label(row);
    let verb = i18n::display(action.label_key());
    let title = i18n::display_with("dialog.group.dynamic.value_group_user", &[("value", &verb)]);
    let mut confirm = Confirm::new(title, name, verb, move |s: &mut State, _| {
        run(s, action, user.clone());
    });
    if action.danger() {
        confirm = confirm.danger();
    }
    s.ui.confirm = Some(confirm);
}

fn run(s: &mut State, action: RowAction, user: String) {
    let moderate = &mut s.features.groups.moderate;
    if !moderate.busy_row.is_empty() {
        return;
    }
    moderate.busy_row = user.clone();
    let (generation, tab) = (moderate.generation, moderate.tab);
    let mut input = json!({ "groupId": moderate.group_id, "userId": user });
    let verb = i18n::display(action.label_key());
    let land = move |s: &mut State, result: Result<Value, String>, _: &mut rune::Tx| {
        let moderate = &mut s.features.groups.moderate;
        if moderate.generation != generation {
            return;
        }
        moderate.busy_row.clear();
        match result {
            Ok(_) => {
                let table = &mut moderate.tables[tab as usize];
                table.rows.retain(|row| record::user_id(row) != user);
                table.selected.remove(&user);
                s.ui.toasts.success(i18n::display_with(
                    "dialog.group.dynamic.value_completed",
                    &[("value", &verb)],
                ));
            }
            Err(error) => s.ui.toasts.error(i18n::labelled(i18n::display_with("dialog.group.toast.value_failed", &[("value", &verb)]), &error)),
        }
    };
    match action {
        RowAction::Kick | RowAction::Unblock => group_call!(s, kick_member, input, land),
        RowAction::Ban => group_call!(s, ban_member, input, land),
        RowAction::Unban => group_call!(s, unban_member, input, land),
        RowAction::DeleteInvite => group_call!(s, delete_invite, input, land),
        RowAction::Accept | RowAction::Reject | RowAction::Block => {
            let answer = if action == RowAction::Accept { "accept" } else { "reject" };
            input["action"] = json!(answer);
            input["block"] = json!(action == RowAction::Block);
            group_call!(s, respond_join_request, input, land);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bulk {
    Kick,
    Ban,
    Unban,
    SaveNote(String),
    AddRoles,
    RemoveRoles,
}

impl Bulk {
    fn json(&self) -> Value {
        match self {
            Self::Kick => json!({ "type": "kick" }),
            Self::Ban => json!({ "type": "ban" }),
            Self::Unban => json!({ "type": "unban" }),
            Self::SaveNote(note) => json!({ "type": "saveNote", "note": note }),
            Self::AddRoles => json!({ "type": "addRoles" }),
            Self::RemoveRoles => json!({ "type": "removeRoles" }),
        }
    }

    #[must_use]
    pub fn label_key(&self) -> &'static str {
        match self {
            Self::Kick => "dialog.group_member_moderation.kick",
            Self::Ban => "dialog.group_member_moderation.ban",
            Self::Unban => "dialog.group_member_moderation.unban",
            Self::SaveNote(_) => "dialog.group_member_moderation.save_note",
            Self::AddRoles => "dialog.group_member_moderation.add_roles",
            Self::RemoveRoles => "dialog.group_member_moderation.remove_roles",
        }
    }
}

/// The selected rows, each with the roles the action would change.
#[must_use]
pub fn targets(s: &State, action: &Bulk) -> Vec<Value> {
    let moderate = &s.features.groups.moderate;
    let table = moderate.table();
    table
        .rows
        .iter()
        .filter(|row| table.selected.contains(record::user_id(row)))
        .map(|row| {
            let held = record::role_ids(row);
            let roles: Vec<&String> = match action {
                Bulk::AddRoles => moderate.roles.iter().filter(|role| !held.contains(role)).collect(),
                Bulk::RemoveRoles => moderate.roles.iter().filter(|role| held.contains(role)).collect(),
                _ => Vec::new(),
            };
            json!({ "userId": record::user_id(row), "roleIds": roles })
        })
        .collect()
}

pub fn ask_bulk(s: &mut State, action: Bulk) {
    let count = s.features.groups.moderate.table().selected.len();
    if count == 0 || s.features.groups.moderate.progress.is_some() {
        return;
    }
    let verb = i18n::display(action.label_key());
    let title = i18n::display_with("dialog.group.dynamic.value_group_user", &[("value", &verb)]);
    let detail = i18n::display_with(
        "dialog.group_member_moderation.bulk_action_confirm",
        &[("count", &count.to_string())],
    );
    let danger = matches!(action, Bulk::Kick | Bulk::Ban);
    let mut confirm = Confirm::new(title, detail, verb, move |s: &mut State, _| {
        run_bulk(s, action.clone());
    });
    if danger {
        confirm = confirm.danger();
    }
    s.ui.confirm = Some(confirm);
}

fn run_bulk(s: &mut State, action: Bulk) {
    let Some(session) = s.store.session.clone() else {
        return;
    };
    let targets = targets(s, &action);
    let moderate = &mut s.features.groups.moderate;
    if targets.is_empty() || moderate.progress.is_some() {
        return;
    }
    moderate.progress = Some((0, u32::try_from(targets.len()).unwrap_or(u32::MAX)));
    let (generation, tab) = (moderate.generation, moderate.tab);
    let input = json!({
        "expectedOwnerUserId": session.user_id,
        "expectedEndpoint": session.endpoint,
        "groupId": moderate.group_id,
        "action": action.json(),
        "targets": targets,
    });
    let verb = i18n::display(action.label_key());
    s.backend.call(
        "app__group_moderation_batch",
        move |host| async move {
            let output = host
                .run_group_moderation_batch(host::input(input)?)
                .await
                .map_err(|e| e.to_string())?;
            serde_json::to_value(output).map_err(|e| e.to_string())
        },
        move |s, result: Result<Value, String>, _| {
            if s.features.groups.moderate.generation == generation {
                finished(s, tab, &verb, result);
            }
        },
    );
}

fn finished(s: &mut State, tab: Tab, verb: &str, result: Result<Value, String>) {
    let moderate = &mut s.features.groups.moderate;
    moderate.progress = None;
    match result {
        Ok(output) => {
            let rows = &moderate.tables[tab as usize].rows;
            for item in output["items"].as_array().into_iter().flatten() {
                if !matches!(str_of(item, "state"), "failed" | "partiallyApplied" | "notAttempted") {
                    continue;
                }
                let user = str_of(item, "userId");
                let name = rows
                    .iter()
                    .find(|row| record::user_id(row) == user)
                    .map_or_else(|| user.to_owned(), record::label);
                s.ui.toasts.error(i18n::labelled(&name, str_of(item, "message")));
            }
            let count = output["succeeded"].as_u64().unwrap_or(0);
            if count > 0 {
                s.ui.toasts.success(i18n::display_with(
                    "dialog.group_member_moderation.bulk_action_completed",
                    &[("count", &count.to_string()), ("value", verb)],
                ));
            }
        }
        Err(error) => s.ui.toasts.error(i18n::labelled(i18n::display_with("dialog.group.toast.value_failed", &[("value", verb)]), &error)),
    }
    moderate.tables[tab as usize].selected.clear();
    load::tab(s, tab);
}

/// The host's report on a running bulk action.
pub fn progress(s: &mut State, payload: &Value) {
    let Some(session) = &s.store.session else {
        return;
    };
    let moderate = &s.features.groups.moderate;
    if str_of(payload, "ownerUserId") != session.user_id
        || str_of(payload, "endpoint") != session.endpoint
        || str_of(payload, "groupId") != moderate.group_id
    {
        return;
    }
    let number = |key: &str| payload[key].as_u64().and_then(|it| u32::try_from(it).ok());
    let running = moderate.progress.is_some();
    if let (true, Some(done), Some(total)) = (running, number("completed"), number("total")) {
        s.features.groups.moderate.progress = Some((done, total));
    }
}
