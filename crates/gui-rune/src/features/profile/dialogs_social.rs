//! Inviting to a group.

use rune::{El, TextEdit, Tx, col, row, text};
use rune_kit::{Dialog, Kit, Spinner, TextField};
use serde_json::{Value, json};

use super::dialogs::{Modal, close, footer};
use super::head;
use super::host::{body, input, json as to_json, load};
use super::model::{array, flag, text as field};
use super::tabs::note;
use crate::i18n;
use crate::state::State;
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub(super) struct Invite {
    pub load: Load,
    pub groups: Vec<Value>,
    /// VRChat did not say what you may do, so every group is offered.
    pub degraded: bool,
    pub search: TextEdit,
    pub chosen: String,
    pub sending: bool,
}


fn invite_edit(s: &mut State) -> Option<&mut Invite> {
    match s.features.profile.modal.as_mut() {
        Some(Modal::GroupInvite(invite)) => Some(invite),
        _ => None,
    }
}

fn endpoint(s: &State) -> String {
    s.store.session.as_ref().map(|me| me.endpoint.clone()).unwrap_or_default()
}

/// The groups that let you invite, unless permissions are unknown.
pub(super) fn can_invite(groups: &[Value], degraded: bool) -> Vec<Value> {
    groups
        .iter()
        .filter(|group| {
            degraded
                || array(group, "permissions")
                    .iter()
                    .filter_map(Value::as_str)
                    .any(|p| p == "*" || p == "group-invites-manage")
        })
        .cloned()
        .collect()
}

pub(super) fn open_group_invite(s: &mut State) {
    s.features.profile.modal =
        Some(Modal::GroupInvite(Box::new(Invite { load: Load::Loading, ..Invite::default() })));
    let (me, endpoint) = (s.store.me().to_owned(), endpoint(s));
    load(
        s,
        "app__user_groups_overview_get",
        move |host| async move {
            let query = input(json!({ "currentUserId": me, "endpoint": endpoint }))?;
            to_json(host.groups().user_groups_overview(query).await)
        },
        |s, result, _tx| {
            let Some(dialog) = invite_edit(s) else { return };
            match result {
                Ok(out) => {
                    dialog.degraded = flag(&out, "permissionsDegraded");
                    dialog.groups = can_invite(array(&out, "groups"), dialog.degraded);
                    dialog.load = Load::Ready;
                }
                Err(error) => dialog.load = Load::Failed(error),
            }
        },
    );
}

fn send_invite(s: &mut State, _tx: &mut Tx) {
    let user = s.features.profile.id.clone();
    let Some(dialog) = invite_edit(s) else { return };
    if dialog.sending || dialog.chosen.is_empty() {
        return;
    }
    dialog.sending = true;
    let group = dialog.chosen.clone();
    load(
        s,
        "app__vrchat_group_invite_send",
        move |host| async move {
            let query = input(json!({ "groupId": group, "userId": user }))?;
            body(host.groups().send_invite(query).await)
        },
        |s, result, _tx| match result {
            Ok(_) => {
                close(s);
                s.ui.toasts.success(i18n::display("dialog.user.success.group_invite_sent"));
            }
            Err(error) => {
                if let Some(dialog) = invite_edit(s) {
                    dialog.sending = false;
                }
                let member = error.ends_with(" is already a member of this group.");
                s.ui.toasts.error(i18n::display(if member {
                    "dialog.user.toast.user_already_group_member"
                } else {
                    "dialog.user.toast.failed_to_send_group_invite"
                }));
            }
        },
    );
}

pub(super) fn invite(s: &State, k: &Kit, layer: &mut Vec<El>, dialog: &Invite) {
    let mut content = col().w_full().gap(8.0);
    match &dialog.load {
        Load::Loading | Load::Idle => content = content.child(Spinner::new().build(k)),
        Load::Failed(error) => content = content.child(note(k, error)),
        Load::Ready => {
            if dialog.degraded {
                content = content.child(note(
                    k,
                    &i18n::display("dialog.user.group_invite.permissions_degraded"),
                ));
            }
            content = content.child(
                TextField::new(
                    i18n::display("dialog.user.group_invite.select_group"),
                    &dialog.search,
                )
                .on_edit(|s: &mut State| match s.features.profile.modal.as_mut() {
                    Some(Modal::GroupInvite(invite)) => &mut invite.search,
                    _ => &mut s.features.profile.json_search,
                })
                .build(k)
                .key("invite-search"),
            );
            let query = dialog.search.text.trim().to_lowercase();
            let found: Vec<&Value> = dialog
                .groups
                .iter()
                .filter(|g| {
                    format!("{} {}", field(g, "name"), field(g, "shortCode"))
                        .to_lowercase()
                        .contains(&query)
                })
                .collect();
            if found.is_empty() {
                let key = if dialog.groups.is_empty() {
                    "dialog.user.group_invite.no_groups"
                } else {
                    "dialog.user.empty.no_results"
                };
                content = content.child(note(k, &i18n::display(key)));
            }
            let list = col().key("invite-groups").w_full().max_h(260.0).scroll(
                rune::ScrollSpec::default(),
            );
            content = content.child(list.children(found.into_iter().map(|group| {
                let id = field(group, "groupId").to_owned();
                let on = dialog.chosen == id;
                let label = match field(group, "shortCode") {
                    "" => field(group, "name").to_owned(),
                    code => format!("{} ({code})", field(group, "name")),
                };
                row()
                    .key(format!("invite-group-{id}"))
                    .role("button")
                    .label(label.clone())
                    .w_full()
                    .h(32.0)
                    .px(8.0)
                    .items_center()
                    .radius(6.0)
                    .fill(if on { k.c.surface_raised } else { rune::Color::TRANSPARENT })
                    .hover_fill(k.c.hover)
                    .on_press(move |s: &mut State| {
                        if let Some(dialog) = invite_edit(s) {
                            dialog.chosen.clone_from(&id);
                        }
                    })
                    .child(text(label).font(k.ty.ui).color(k.c.text_base).truncate())
            })));
        }
    }
    let ready = !dialog.sending && !dialog.chosen.is_empty();
    content = content.child(footer(
        k,
        i18n::display("dialog.user.actions.invite"),
        ready,
        send_invite,
    ));
    let detail =
        i18n::display_with("dialog.user.group_invite.description", &[("value", &head::name(s))]);
    Dialog::new("profile-group-invite", i18n::display("dialog.user.actions.invite_to_group"))
        .open(true)
        .description(detail)
        .width(420.0)
        .fit()
        .child(super::dialogs::padded(content))
        .on_close(close)
        .build(k, layer);
}
