//! Quick kick or ban, across the groups you moderate.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit, Spinner};
use serde_json::{Value, json};

use super::dialogs::{Modal, Quick, close};
use super::head;
use super::host::{input, json as to_json, load};
use super::model::{array, first, flag, number, text as field};
use super::tabs::note;
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;

fn quick_edit(s: &mut State) -> Option<&mut Quick> {
    match s.features.profile.modal.as_mut() {
        Some(Modal::GroupModeration(quick)) => Some(quick),
        _ => None,
    }
}

fn endpoint(s: &State) -> String {
    s.store.session.as_ref().map(|me| me.endpoint.clone()).unwrap_or_default()
}

pub(super) fn open_group_moderation(s: &mut State) {
    s.features.profile.modal =
        Some(Modal::GroupModeration(Box::new(Quick { load: Load::Loading, ..Quick::default() })));
    let (me, target, endpoint) =
        (s.store.me().to_owned(), s.features.profile.id.clone(), endpoint(s));
    load(
        s,
        "app__user_group_quick_moderation_get",
        move |host| async move {
            let query = input(json!({
                "currentUserId": me, "targetUserId": target, "endpoint": endpoint,
            }))?;
            to_json(host.groups().quick_moderation(query).await)
        },
        |s, result, _tx| {
            if let Ok(out) = &result {
                if flag(out, "stale") {
                    s.ui.toasts.info(i18n::display("dialog.user.group_moderation.stale"));
                }
                let missed = number(out, "membershipErrorCount");
                if missed > 0 {
                    s.ui.toasts.info(i18n::display_with(
                        "dialog.user.group_moderation.membership_partial",
                        &[("count", &missed.to_string())],
                    ));
                }
            }
            let Some(dialog) = quick_edit(s) else { return };
            match result {
                Ok(out) => {
                    dialog.out = out;
                    dialog.load = Load::Ready;
                }
                Err(error) => dialog.load = Load::Failed(error),
            }
        },
    );
}

/// Kick or ban, after one more question asked on top of the dialog.
fn ask(s: &mut State, group: String, name: String, ban: bool) {
    let who = head::name(s);
    let (action, verb) = if ban {
        (i18n::display("dialog.group_member_moderation.ban"), "ban")
    } else {
        (i18n::display("dialog.group_member_moderation.kick"), "kick")
    };
    let user = s.features.profile.id.clone();
    let title = i18n::labelled(&action, &who);
    s.ui.confirm = Some(
        crate::ui::Confirm::new(title, name.clone(), action, move |s, _tx| {
            if s.features.profile.id == user {
                run(s, group.clone(), name.clone(), verb);
            }
        })
        .danger(),
    );
}

fn run(s: &mut State, group: String, name: String, verb: &'static str) {
    let (me, target, endpoint) =
        (s.store.me().to_owned(), s.features.profile.id.clone(), endpoint(s));
    let Some(dialog) = quick_edit(s) else { return };
    dialog.busy.clone_from(&group);
    let sent = group.clone();
    load(
        s,
        "app__user_group_quick_moderation_action",
        move |host| async move {
            let query = input(json!({
                "currentUserId": me, "targetUserId": target, "groupId": sent,
                "endpoint": endpoint, "action": verb,
            }))?;
            to_json(host.groups().run_quick_moderation_action(query).await)
        },
        move |s, result: Result<Value, String>, _tx| {
            if let Some(dialog) = quick_edit(s) {
                dialog.busy.clear();
                if result.is_ok() && verb == "kick" {
                    if let Some(groups) =
                        dialog.out.get_mut("kickGroups").and_then(Value::as_array_mut)
                    {
                        groups.retain(|g| field(g, "groupId") != group);
                    }
                }
            }
            match result {
                Ok(_) => s.ui.toasts.success(i18n::display_with(
                    &format!("dialog.user.group_moderation.{verb}_success"),
                    &[("value", &name)],
                )),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

fn group_rows(k: &Kit, dialog: &Quick, key: &str, ban: bool) -> El {
    let groups = array(&dialog.out, key);
    if groups.is_empty() {
        return note(k, &i18n::display("common.no_data"));
    }
    col().w_full().children(groups.iter().map(|group| {
        let id = field(group, "groupId").to_owned();
        let name = first(group, &["name", "groupId"]).to_owned();
        let detail = [field(group, "membershipLabel"), field(group, "roleLabel")]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        let label = if ban {
            i18n::display("dialog.group_member_moderation.ban")
        } else {
            i18n::display("dialog.group_member_moderation.kick")
        };
        let (open_id, open_name) = (id.clone(), name.clone());
        let manage = id.clone();
        let button = Button::new(label)
            .variant(ButtonVariant::Danger)
            .control_size(ControlSize::Small)
            .disabled(!dialog.busy.is_empty())
            .on_press({
                let (id, name) = (id.clone(), name.clone());
                move |s: &mut State| ask(s, id.clone(), name.clone(), ban)
            })
            .build(k)
            .key(format!("{key}-{id}"));
        row()
            .w_full()
            .h(40.0)
            .gap(8.0)
            .items_center()
            .child(
                col()
                    .key(format!("{key}-open-{manage}"))
                    .role("button")
                    .label(open_name.clone())
                    .grow(1.0)
                    .w(0.0)
                    .on_press_tx(move |s: &mut State, tx| {
                        close(s);
                        crate::shell::inspect(s, Kind::Group, &open_id, &open_name, tx);
                    })
                    .child(text(name).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                    .child(text(detail).font(k.ty.small).color(k.c.text_muted).truncate()),
            )
            .child(button)
    }))
}

pub(super) fn moderation(s: &State, k: &Kit, layer: &mut Vec<El>, dialog: &Quick) {
    let content = match &dialog.load {
        Load::Loading | Load::Idle => col().child(Spinner::new().build(k)),
        Load::Failed(error) => col().child(note(k, error)),
        Load::Ready => col()
            .key("moderation-groups")
            .max_h(380.0)
            .scroll(rune::ScrollSpec::default())
            .child(crate::ui::section(
                k,
                &i18n::t("ui.profile.kick_from", "Kick from"),
                [group_rows(k, dialog, "kickGroups", false)],
            ))
            .child(crate::ui::section(
                k,
                &i18n::t("ui.profile.ban_from", "Ban from"),
                [group_rows(k, dialog, "banGroups", true)],
            )),
    };
    let manage = Button::new(i18n::display("dialog.user.actions.group_moderation"))
        .variant(ButtonVariant::Neutral)
        .on_press_tx(|s: &mut State, tx| {
            close(s);
            crate::shell::go(s, crate::state::Route::Tools, tx);
            s.ui.open = Some("tool:group-moderation".to_owned());
        })
        .build(k)
        .key("moderation-manage");
    Dialog::new("profile-group-moderation", i18n::display("dialog.user.group_moderation.title"))
        .open(true)
        .description(head::name(s))
        .width(460.0)
        .fit()
        .child(super::dialogs::padded(
            col().w_full().child(content.w_full()).child(row().w_full().pt(8.0).child(manage)),
        ))
        .on_close(close)
        .build(k, layer);
}
