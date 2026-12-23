//! The roles dialog's data and changes.

use serde_json::{Value, json};

use super::api::group_call;
use super::editor::{self, Open};
use super::load;
use super::model::{can_any, list, str_of, strings};
use super::roles_model::{self, Editability, Form, Permission, Viewer};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

/// The selection that means a role not yet made.
pub const NEW: &str = "new";

#[derive(Debug, Clone, Default)]
pub struct Roles {
    pub load: Load,
    pub rows: Vec<Value>,
    pub permissions: Vec<Permission>,
    pub mine: Vec<String>,
    /// Empty for the list, `NEW`, or a role id.
    pub selected: String,
    pub form: Form,
    pub saving: bool,
}

pub fn may_edit(group: &Value) -> bool {
    can_any(group, &["group-roles-manage", "group-default-role-manage"])
}

pub fn viewer(s: &State) -> Viewer {
    Viewer::of(&s.features.groupview.profile, &s.features.groupview.roles.mine)
}

pub fn role<'a>(rows: &'a [Value], id: &str) -> Option<&'a Value> {
    rows.iter().find(|it| !id.is_empty() && str_of(it, "id") == id)
}

pub fn editability(s: &State) -> Editability {
    let data = &s.features.groupview.roles;
    roles_model::editability(role(&data.rows, &data.selected), &data.rows, &viewer(s))
}

pub fn open(s: &mut State) {
    editor::open(s, Open::Roles);
    s.features.groupview.roles = Roles {
        mine: strings(&s.features.groupview.profile["myMember"]["roleIds"]),
        ..Roles::default()
    };
    reload(s);
}

pub fn select(s: &mut State, id: &str) {
    let data = &mut s.features.groupview.roles;
    data.selected = id.to_owned();
    data.form = Form::of(role(&data.rows, id));
}

pub fn reload(s: &mut State) {
    s.features.groupview.roles.load = Load::Loading;
    if !may_edit(&s.features.groupview.profile) {
        let mut rows = list(s.features.groupview.profile["roles"].clone(), "roles");
        roles_model::sort(&mut rows);
        let data = &mut s.features.groupview.roles;
        data.permissions = roles_model::view_only_definitions(&rows);
        data.rows = rows;
        data.load = Load::Ready;
        return;
    }
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let group = id.clone();
    let input = json!({ "groupId": id });
    group_call!(s, permissions, input, move |s: &mut State, result: Result<Value, String>, _| {
        if !s.features.groupview.is(&group, generation) {
            return;
        }
        match result {
            Ok(body) => s.features.groupview.roles.permissions = roles_model::definitions(&list(body, "permissions")),
            Err(error) => failed(s, "dialog.group_roles.load_failed", &error),
        }
    });
    let input = json!({ "groupId": id });
    group_call!(s, roles, input, move |s: &mut State, result: Result<Value, String>, _| {
        if !s.features.groupview.is(&id, generation) {
            return;
        }
        match result {
            Ok(body) => {
                let mut rows = list(body, "roles");
                roles_model::sort(&mut rows);
                s.features.groupview.roles.rows = rows;
                s.features.groupview.roles.load = Load::Ready;
            }
            Err(error) => {
                failed(s, "dialog.group_roles.load_failed", &error);
                s.features.groupview.roles.load = Load::Failed(error);
            }
        }
    });
}

fn failed(s: &mut State, key: &str, error: &str) {
    s.ui.toasts.error(format!("{}: {error}", i18n::display(key)));
}

/// After a change: say so, read the roles and the group again.
fn changed(s: &mut State, id: &str, generation: u64, result: Result<(), String>, done: &str, failure: &str) {
    s.features.groupview.roles.saving = false;
    let ok = result.is_ok();
    match result {
        Ok(()) if !done.is_empty() => s.ui.toasts.success(i18n::display(done)),
        Ok(()) => {}
        Err(error) => failed(s, failure, &error),
    }
    if ok && s.features.groupview.is(id, generation) {
        reload(s);
        load::profile(s);
    }
}

fn start(s: &mut State) -> Option<(String, u64)> {
    if s.features.groupview.roles.saving {
        return None;
    }
    s.features.groupview.roles.saving = true;
    Some((s.features.groupview.id.clone(), s.features.groupview.generation))
}

pub fn save(s: &mut State) {
    let data = s.features.groupview.roles.clone();
    let may = editability(s);
    if may.read_only || data.form.name.text.trim().is_empty() || data.selected.is_empty() {
        return;
    }
    let Some((id, generation)) = start(s) else {
        return;
    };
    let params = roles_model::mutation(&data.form, may);
    let creating = data.selected == NEW;
    let group = id.clone();
    let land = move |s: &mut State, result: Result<Value, String>, _: &mut rune::Tx| {
        if creating && s.features.groupview.is(&group, generation) {
            if let Ok(body) = &result {
                s.features.groupview.roles.selected = str_of(body, "id").to_owned();
            }
        }
        changed(s, &group, generation, result.map(|_| ()), "dialog.group_roles.saved", "dialog.group_roles.save_failed");
    };
    if creating {
        let input = json!({ "groupId": id, "params": params });
        group_call!(s, create_role, input, land);
    } else {
        let input = json!({ "groupId": id, "roleId": data.selected, "params": params });
        group_call!(s, update_role, input, land);
    }
}

pub fn delete(s: &mut State, role_id: String) {
    let Some((id, generation)) = start(s) else {
        return;
    };
    let input = json!({ "groupId": id, "roleId": role_id });
    group_call!(s, delete_role, input, move |s: &mut State, result: Result<Value, String>, _| {
        if result.is_ok() && s.features.groupview.roles.selected == role_id {
            select(s, "");
        }
        changed(s, &id, generation, result.map(|_| ()), "dialog.group_roles.deleted", "dialog.group_roles.delete_failed");
    });
}

pub fn toggle_own(s: &mut State, role_id: String) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let Some((id, generation)) = start(s) else {
        return;
    };
    let assigned = s.features.groupview.roles.mine.contains(&role_id);
    let input = json!({ "groupId": id, "userId": me, "roleId": role_id });
    let land = move |s: &mut State, result: Result<Value, String>, _: &mut rune::Tx| {
        if let Ok(body) = &result {
            if s.features.groupview.is(&id, generation) {
                let mine = &mut s.features.groupview.roles.mine;
                if body.is_array() {
                    *mine = strings(body);
                } else if assigned {
                    mine.retain(|it| *it != role_id);
                } else {
                    mine.push(role_id.clone());
                }
            }
        }
        let done = if assigned {
            "dialog.group_roles.self_role_removed"
        } else {
            "dialog.group_roles.self_role_added"
        };
        changed(s, &id, generation, result.map(|_| ()), done, "dialog.group_roles.self_role_failed");
    };
    if assigned {
        group_call!(s, remove_member_role, input, land);
    } else {
        group_call!(s, add_member_role, input, land);
    }
}

/// Moves a role one place, one update per role that changes order.
pub fn shift(s: &mut State, section: &[String], role_id: &str, up: bool) {
    let data = &s.features.groupview.roles;
    let Some(updates) = roles_model::reorder(&data.rows, section, role_id, up, &viewer(s)) else {
        return;
    };
    let Some((id, generation)) = start(s) else {
        return;
    };
    reorder_next(s, id, generation, updates);
}

fn reorder_next(s: &mut State, id: String, generation: u64, mut updates: Vec<(String, i64)>) {
    let Some((role_id, order)) = updates.pop() else {
        changed(s, &id, generation, Ok(()), "", "dialog.group_roles.save_failed");
        return;
    };
    let input = json!({ "groupId": id, "roleId": role_id, "params": { "order": order } });
    group_call!(s, update_role, input, move |s: &mut State, result: Result<Value, String>, _| {
        match result {
            Ok(_) => reorder_next(s, id, generation, updates),
            Err(error) => changed(s, &id, generation, Err(error), "", "dialog.group_roles.save_failed"),
        }
    });
}
