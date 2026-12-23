//! The group's role rules: who may change what, and how roles are reordered.

use rune::TextEdit;
use serde_json::{Map, Value, json};

use super::model::{can, str_of, strings};

pub const NAME_MAX: usize = 64;
pub const DESCRIPTION_MAX: usize = 512;

#[derive(Debug, Clone, Default)]
pub struct Form {
    pub name: TextEdit,
    pub description: TextEdit,
    pub self_assignable: bool,
    pub added_on_join: bool,
    pub requires_two_factor: bool,
    pub requires_purchase: bool,
    pub permissions: Vec<String>,
}

impl Form {
    pub fn of(role: Option<&Value>) -> Self {
        let empty = Value::Null;
        let role = role.unwrap_or(&empty);
        Self {
            name: TextEdit::new(str_of(role, "name").to_owned()),
            description: TextEdit::new(str_of(role, "description").to_owned()),
            self_assignable: flag(role, "isSelfAssignable"),
            added_on_join: flag(role, "isAddedOnJoin"),
            requires_two_factor: flag(role, "requiresTwoFactor"),
            requires_purchase: flag(role, "requiresPurchase"),
            permissions: strings(&role["permissions"]),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Viewer {
    pub manage: bool,
    pub manage_default: bool,
    pub assign: bool,
    pub my_roles: Vec<String>,
    pub member: bool,
}

impl Viewer {
    pub fn of(group: &Value, my_roles: &[String]) -> Self {
        Self {
            manage: can(group, "group-roles-manage"),
            manage_default: can(group, "group-default-role-manage"),
            assign: can(group, "group-roles-assign"),
            my_roles: my_roles.to_vec(),
            member: str_of(&group["myMember"], "membershipStatus") == "member",
        }
    }

    fn holds(&self, role: &Value) -> bool {
        self.my_roles.iter().any(|id| id == str_of(role, "id"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Editability {
    pub read_only: bool,
    pub details: bool,
    pub flags: bool,
    pub permissions: bool,
}

pub fn flag(role: &Value, key: &str) -> bool {
    role[key].as_bool() == Some(true)
}

fn order(role: &Value) -> i64 {
    role["order"].as_i64().unwrap_or(0)
}

/// Highest first.
pub fn sort(roles: &mut [Value]) {
    roles.sort_by_key(order);
}

pub fn is_owner(role: &Value) -> bool {
    strings(&role["permissions"]).iter().any(|it| it == "*")
}

pub fn is_default(role: &Value) -> bool {
    flag(role, "defaultRole")
}

fn highest(roles: &[Value], viewer: &Viewer) -> i64 {
    roles.iter().filter(|role| viewer.holds(role)).map(order).min().unwrap_or(i64::MAX)
}

pub fn can_modify(role: &Value, roles: &[Value], viewer: &Viewer) -> bool {
    if is_default(role) {
        true
    } else if is_owner(role) {
        viewer.holds(role)
    } else {
        order(role) > highest(roles, viewer)
    }
}

pub fn is_locked(role: &Value, roles: &[Value], viewer: &Viewer) -> bool {
    is_default(role) || is_owner(role) || !can_modify(role, roles, viewer)
}

/// What of `role` may be changed; `None` is a new role.
pub fn editability(role: Option<&Value>, roles: &[Value], viewer: &Viewer) -> Editability {
    let default = role.is_some_and(is_default);
    let owner = role.is_some_and(is_owner);
    let allowed = if default { viewer.manage_default } else { viewer.manage };
    let read_only = !allowed || role.is_some_and(|role| !can_modify(role, roles, viewer));
    let details = read_only || default;
    Editability { read_only, details, flags: details || owner, permissions: read_only || owner }
}

pub fn can_toggle_own(role: &Value, roles: &[Value], viewer: &Viewer) -> bool {
    if !viewer.member || is_default(role) || is_owner(role) {
        return false;
    }
    flag(role, "isSelfAssignable") || (viewer.assign && order(role) > highest(roles, viewer))
}

/// The request's `params`: only what may be changed is sent.
pub fn mutation(form: &Form, may: Editability) -> Value {
    let mut params = Map::new();
    if !may.details {
        params.insert("name".into(), json!(form.name.text.trim()));
        params.insert("description".into(), json!(form.description.text.trim()));
        params.insert("requiresTwoFactor".into(), json!(form.requires_two_factor));
    }
    if !may.flags {
        params.insert("isSelfAssignable".into(), json!(form.self_assignable));
        params.insert("isAddedOnJoin".into(), json!(form.added_on_join));
        params.insert("requiresPurchase".into(), json!(form.requires_purchase));
    }
    if !may.permissions {
        let permissions: Vec<&String> = form.permissions.iter().filter(|it| *it != "*").collect();
        params.insert("permissions".into(), json!(permissions));
    }
    Value::Object(params)
}

/// The new `order` of every role that changes when `id` moves one place within
/// `section`. `None` when it cannot: a locked role would have to move.
pub fn reorder(roles: &[Value], section: &[String], id: &str, up: bool, viewer: &Viewer) -> Option<Vec<(String, i64)>> {
    let from = section.iter().position(|it| it == id)?;
    let to = if up { from.checked_sub(1)? } else { from + 1 };
    if to >= section.len() {
        return None;
    }
    let find = |id: &str| roles.iter().find(|role| str_of(role, "id") == id);
    let current: Vec<&Value> = section.iter().filter_map(|id| find(id)).collect();
    if current.len() != section.len() {
        return None;
    }
    let mut moved = current.clone();
    moved.swap(from, to);
    let mut updates = Vec::new();
    for (slot, role) in current.iter().zip(&moved) {
        if str_of(slot, "id") == str_of(role, "id") {
            continue;
        }
        if is_locked(role, roles, viewer) {
            return None;
        }
        updates.push((str_of(role, "id").to_owned(), order(slot)));
    }
    Some(updates)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permission {
    pub name: String,
    pub label: String,
    pub help: String,
    pub management: bool,
}

pub fn definitions(rows: &[Value]) -> Vec<Permission> {
    rows.iter()
        .map(|it| {
            let name = str_of(it, "name").to_owned();
            let label = match str_of(it, "displayName") {
                "" => name.clone(),
                label => label.to_owned(),
            };
            Permission { name, label, help: str_of(it, "help").to_owned(), management: flag(it, "isManagementPermission") }
        })
        .filter(|it| !it.name.is_empty() && it.name != "*")
        .collect()
}

/// Without the right to edit, the names the roles hold are all there is.
pub fn view_only_definitions(roles: &[Value]) -> Vec<Permission> {
    let mut names: Vec<String> = roles.iter().flat_map(|role| strings(&role["permissions"])).collect();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter(|name| name != "*")
        .map(|name| Permission { label: name.clone(), name, help: String::new(), management: false })
        .collect()
}
