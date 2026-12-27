//! Unfriending, one at a time or a whole selection.

use serde_json::{Value, json};

use crate::features::people::host::{input, text, value};
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

pub fn ask_unfriend(s: &mut State, id: &str) {
    let Some(friend) = s.features.people.list.by_id(id) else { return };
    let (id, name) = (friend.id.clone(), friend.name.clone());
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("view.friends.modal.unfriend_user"),
            name.clone(),
            i18n::display("view.friends.modal.unfriend"),
            move |s: &mut State, _tx| unfriend(s, id.clone(), name.clone()),
        )
        .danger(),
    );
}

fn unfriend(s: &mut State, id: String, name: String) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    s.features.people.list.busy.insert(id.clone());
    let request = json!({ "targetUserId": id, "targetDisplayName": name });
    s.backend.call(
        "social_unfriend",
        move |host| async move {
            let output = host.social().unfriend(input(request)?).await.map_err(|e| e.to_string())?;
            value(output)
        },
        move |s, result, _tx| {
            if s.store.me() != me {
                return;
            }
            s.features.people.list.busy.remove(&id);
            match result {
                Ok(outcome) => {
                    if text(&outcome, "status") == "remoteOkLocalFailed" {
                        s.ui.toasts.error(i18n::display(
                            "dialog.user.toast.applied_on_vrchat_but_local_update_failed",
                        ));
                    } else {
                        s.ui.toasts.success(i18n::display_with(
                            "view.friends.dynamic.unfriended_value",
                            &[("value", &name)],
                        ));
                    }
                    removed(s, &[id]);
                }
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

fn removed(s: &mut State, ids: &[String]) {
    let mut changed = false;
    for id in ids {
        if s.store.roster.friends.remove(id).is_some() {
            changed = true;
        }
        s.features.people.list.selected.remove(id);
    }
    if changed {
        s.store.roster.touch();
    }
    crate::features::people::log::changed(s);
    super::rebuild(s);
}

/// The selected friends that are still on screen, in table order.
fn selection(s: &State) -> Vec<(String, String)> {
    let list = &s.features.people.list;
    (0..list.shown.len())
        .filter_map(|at| list.row(at))
        .filter(|row| list.selected.contains(&row.id))
        .map(|row| (row.id.clone(), row.name.clone()))
        .collect()
}

pub fn ask_bulk(s: &mut State) {
    let targets = selection(s);
    if targets.is_empty() {
        return;
    }
    let names: Vec<&str> = targets.iter().take(30).map(|t| t.1.as_str()).collect();
    let more = targets.len().saturating_sub(30);
    let mut detail = names.join(", ");
    if more > 0 {
        detail.push(' ');
        detail.push_str(&i18n::t("ui.people.and_more", "and {count} more").replace("{count}", &more.to_string()));
    }
    let title = i18n::display_with(
        "view.friends.dynamic.unfriend_value_friends",
        &[("value", &targets.len().to_string())],
    );
    s.ui.confirm = Some(
        Confirm::new(title, detail, i18n::display("view.friends.modal.unfriend"), move |s, _tx| {
            bulk(s, targets.clone());
        })
        .danger(),
    );
}

fn bulk(s: &mut State, targets: Vec<(String, String)>) {
    let me = s.store.me().to_owned();
    let list = &mut s.features.people.list;
    list.bulk_running = true;
    list.busy.extend(targets.iter().map(|t| t.0.clone()));
    let request = json!({
        "targets": targets
            .iter()
            .map(|(id, name)| json!({ "userId": id, "displayName": name }))
            .collect::<Vec<_>>(),
    });
    s.backend.call(
        "social_unfriend_selection",
        move |host| async move {
            let output =
                host.social().unfriend_selection(input(request)?).await.map_err(|e| e.to_string())?;
            value(output)
        },
        move |s, result, _tx| {
            if s.store.me() != me {
                return;
            }
            s.features.people.list.bulk_running = false;
            for (id, _) in &targets {
                s.features.people.list.busy.remove(id);
            }
            match result {
                Ok(outcome) => bulk_done(s, &outcome, &targets),
                Err(error) => s.ui.toasts.error(error),
            }
        },
    );
}

/// Reports each failure and forgets the friends who are gone.
pub fn bulk_done(s: &mut State, outcome: &Value, targets: &[(String, String)]) {
    if outcome.get("scopeChanged").and_then(Value::as_bool) == Some(true) {
        return;
    }
    let mut gone = Vec::new();
    for item in outcome.get("items").and_then(Value::as_array).into_iter().flatten() {
        let id = text(item, "userId").to_owned();
        match text(item, "state") {
            "applied" => gone.push(id),
            "remoteOkLocalFailed" => {
                gone.push(id);
                s.ui.toasts.error(i18n::display(
                    "dialog.user.toast.applied_on_vrchat_but_local_update_failed",
                ));
            }
            _ => {
                let name = targets.iter().find(|t| t.0 == id).map_or(id.as_str(), |t| t.1.as_str());
                let message = text(item, "message");
                s.ui.toasts.error(if message.is_empty() {
                    i18n::display_with("view.friends.toast.failed_to_unfriend_value", &[("value", name)])
                } else {
                    i18n::labelled(name, message)
                });
            }
        }
    }
    if !gone.is_empty() {
        s.ui.toasts.success(i18n::display_with(
            "view.friends.dynamic.unfriended_value_friends",
            &[("value", &gone.len().to_string())],
        ));
        removed(s, &gone);
    }
}
