//! Reading the groups one may moderate, then the chosen group's lists.

use std::collections::HashSet;
use std::time::Duration;

use rune::Tx;
use serde_json::{Value, json};

use super::{ModGroup, Moderate, Tab, record};
use crate::features::groups::host::{self, group_call, str_of};
use crate::i18n;
use crate::state::State;
use crate::store::Load;

const PAGE: usize = 100;
const MAX_PAGES: usize = 50;
const PERMISSIONS: [&str; 6] = [
    "group-members-manage",
    "group-members-remove",
    "group-bans-manage",
    "group-roles-assign",
    "group-invites-manage",
    "group-audit-view",
];

/// Starts over for another account, then reads the groups.
pub fn open(s: &mut State) {
    let me = s.store.me().to_owned();
    if s.features.groups.moderate.owner != me {
        let generation = s.features.groups.moderate.generation + 1;
        s.features.groups.moderate = Moderate { owner: me, generation, ..Default::default() };
    }
    super::grid::load(s);
    if s.features.groups.moderate.groups_load == Load::Ready {
        preselect(s);
    } else {
        groups(s);
    }
}

pub fn groups(s: &mut State) {
    let Some(session) = s.store.session.clone() else {
        return;
    };
    s.features.groups.moderate.groups_load = Load::Loading;
    let owner = session.user_id.clone();
    let input = json!({ "currentUserId": session.user_id, "endpoint": session.endpoint });
    s.backend.call(
        "group_user_groups_overview",
        move |host| async move {
            let output = host
                .groups()
                .user_groups_overview(host::input(input)?)
                .await
                .map_err(|e| e.to_string())?;
            serde_json::to_value(output).map_err(|e| e.to_string())
        },
        move |s, result: Result<Value, String>, _| {
            if s.features.groups.moderate.owner != owner {
                return;
            }
            match result {
                Ok(output) => apply_groups(s, output),
                Err(error) => {
                    s.features.groups.moderate.groups_load = Load::Failed(i18n::labelled(i18n::display("host.tools_dialogs.toast.failed_to_load_moderatable_groups"), &error));
                }
            }
        },
    );
}

pub fn apply_groups(s: &mut State, output: Value) {
    let moderate = &mut s.features.groups.moderate;
    moderate.degraded = output["permissionsDegraded"] == true;
    moderate.groups = host::list(output, "groups")
        .iter()
        .filter(|group| {
            host::strings(&group["permissions"])
                .iter()
                .any(|it| it == "*" || PERMISSIONS.contains(&it.as_str()))
        })
        .map(|group| ModGroup {
            id: str_of(group, "groupId").to_owned(),
            name: crate::searchpage::replace_bio_symbols(str_of(group, "name")),
            icon_url: str_of(group, "iconUrl").to_owned(),
            member_count: group["memberCount"].as_i64(),
        })
        .collect();
    moderate.groups_load = Load::Ready;
    preselect(s);
}

/// The group on the details panel is the one the user came from; an only one needs no choice.
fn preselect(s: &mut State) {
    let from = s.features.groupview.id.clone();
    let moderate = &s.features.groups.moderate;
    if moderate.group_id != from && moderate.groups.iter().any(|group| group.id == from) {
        choose(s, &from);
    } else if moderate.group_id.is_empty() && moderate.groups.len() == 1 {
        let only = moderate.groups[0].id.clone();
        choose(s, &only);
    }
}

pub fn choose(s: &mut State, group_id: &str) {
    let moderate = &mut s.features.groups.moderate;
    moderate.generation += 1;
    moderate.group_id = group_id.to_owned();
    moderate.profile = Value::Null;
    moderate.tables = Default::default();
    moderate.members = Default::default();
    moderate.logs = Default::default();
    moderate.note = Default::default();
    moderate.roles.clear();
    moderate.progress = None;
    moderate.busy_row.clear();
    moderate.import = None;
    profile(s);
}

pub fn profile(s: &mut State) {
    let moderate = &mut s.features.groups.moderate;
    moderate.profile_load = Load::Loading;
    let generation = moderate.generation;
    let input = json!({ "groupId": moderate.group_id, "includeRoles": true });
    group_call!(s, get, input, move |s, result: Result<Value, String>, _| {
        let moderate = &mut s.features.groups.moderate;
        if moderate.generation != generation {
            return;
        }
        match result {
            Ok(profile) => {
                moderate.profile = profile;
                moderate.profile_load = Load::Ready;
                if !moderate.allows(moderate.tab) {
                    moderate.tab = Tab::ALL.into_iter().find(|tab| moderate.allows(*tab)).unwrap_or_default();
                }
                if moderate.allows(moderate.tab) {
                    tab(s, moderate_tab(s));
                }
            }
            Err(error) => {
                moderate.profile_load = Load::Failed(i18n::labelled(i18n::display("host.tools_dialogs.toast.failed_to_open_group_moderation"), &error));
            }
        }
    });
}

fn moderate_tab(s: &State) -> Tab {
    s.features.groups.moderate.tab
}

pub fn show_tab(s: &mut State, shown: Tab) {
    s.features.groups.moderate.tab = shown;
    if s.features.groups.moderate.table().load == Load::Idle {
        tab(s, shown);
    }
}

/// Reads a tab's rows again.
pub fn tab(s: &mut State, tab: Tab) {
    match tab {
        Tab::Members => members(s, false),
        Tab::Logs => super::logs::load(s),
        _ => whole(s, tab),
    }
}

/// Every page of a list that is filtered on this side.
fn whole(s: &mut State, tab: Tab) {
    let moderate = &mut s.features.groups.moderate;
    let group = moderate.group_id.clone();
    let table = &mut moderate.tables[tab as usize];
    table.generation += 1;
    table.load = Load::Loading;
    let (wanted, generation) = (table.generation, moderate.generation);
    let name = match tab {
        Tab::Bans => "group_bans",
        Tab::Invites => "group_invites",
        _ => "group_join_requests",
    };
    s.backend.call(
        name,
        move |host| async move {
            let groups = host.groups();
            let mut rows = Vec::new();
            for page in 0..MAX_PAGES {
                let mut input = json!({ "groupId": group, "n": PAGE, "offset": page * PAGE });
                let response = match tab {
                    Tab::Bans => groups.bans(host::input(input)?).await,
                    Tab::Invites => groups.invites(host::input(input)?).await,
                    _ => {
                        input["blocked"] = json!(tab == Tab::Blocked);
                        groups.join_requests(host::input(input)?).await
                    }
                };
                let key = if tab == Tab::Blocked { "requests" } else { tab.key() };
                let found = host::list(host::unwrap(response)?, key);
                let full = found.len() >= PAGE;
                rows.extend(found);
                if !full {
                    break;
                }
            }
            Ok::<_, String>(rows)
        },
        move |s, result: Result<Vec<Value>, String>, _| {
            let moderate = &mut s.features.groups.moderate;
            if moderate.generation != generation || moderate.tables[tab as usize].generation != wanted {
                return;
            }
            let table = &mut moderate.tables[tab as usize];
            match result {
                Ok(rows) => {
                    table.rows = rows;
                    table.load = Load::Ready;
                }
                Err(error) => table.load = Load::Failed(error),
            }
        },
    );
}

/// One page of members, or of a name search; `more` adds the next page.
pub fn members(s: &mut State, more: bool) {
    let moderate = &mut s.features.groups.moderate;
    let query = moderate.members.search.text.trim().to_owned();
    let searching = !query.is_empty();
    if more && (moderate.members.loading_more || !moderate.members.has_more) {
        return;
    }
    let table = &mut moderate.tables[Tab::Members as usize];
    if !more {
        table.generation += 1;
        table.rows.clear();
        table.selected.clear();
        moderate.members.has_more = false;
    }
    // Shorter searches answer nothing.
    if searching && query.chars().count() < 3 {
        table.load = Load::Ready;
        moderate.members.loading_more = false;
        return;
    }
    if more {
        moderate.members.loading_more = true;
    } else {
        table.load = Load::Loading;
    }
    let (wanted, generation, offset) = (table.generation, moderate.generation, table.rows.len());
    let mut input = json!({ "groupId": moderate.group_id, "n": PAGE, "offset": offset });
    if searching {
        input["query"] = json!(query);
    } else {
        input["sort"] = json!(if moderate.members.oldest_first { "joinedAt:asc" } else { "joinedAt:desc" });
        input["roleId"] = json!(moderate.members.role);
    }
    let name = if searching { "group_search_members" } else { "group_members" };
    s.backend.call(
        name,
        move |host| async move {
            let groups = host.groups();
            let response = if searching {
                groups.search_members(host::input(input)?).await
            } else {
                groups.members(host::input(input)?).await
            };
            let key = if searching { "results" } else { "members" };
            Ok::<_, String>(host::list(host::unwrap(response)?, key))
        },
        move |s, result: Result<Vec<Value>, String>, _| {
            let moderate = &mut s.features.groups.moderate;
            if moderate.generation != generation || moderate.tables[0].generation != wanted {
                return;
            }
            moderate.members.loading_more = false;
            let table = &mut moderate.tables[0];
            match result {
                Ok(rows) => {
                    moderate.members.has_more = rows.len() >= PAGE;
                    append_members(&mut table.rows, rows);
                    table.load = Load::Ready;
                }
                Err(error) if more => s.ui.toasts.error(error),
                Err(error) => table.load = Load::Failed(error),
            }
        },
    );
}

/// Searches once the typing pauses.
pub fn typed(s: &mut State, _tx: &mut Tx) {
    let members = &mut s.features.groups.moderate.members;
    members.typed += 1;
    let typed = members.typed;
    s.backend.call(
        "debounce",
        |_| async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            Ok::<_, String>(())
        },
        move |s, _: Result<(), String>, _| {
            if s.features.groups.moderate.members.typed == typed {
                self::members(s, false);
            }
        },
    );
}

/// Adds a page. Joins and leaves shift VRChat's offsets, so a page can repeat
/// someone already listed.
fn append_members(rows: &mut Vec<Value>, page: Vec<Value>) {
    let mut seen: HashSet<String> = rows.iter().map(|row| record::user_id(row).to_owned()).collect();
    rows.extend(page.into_iter().filter(|row| {
        let id = record::user_id(row);
        id.is_empty() || seen.insert(id.to_owned())
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_member_listed_twice_by_shifting_pages_shows_once() {
        let member = |id: &str| json!({ "userId": id });
        let mut rows = vec![member("usr_a"), member("usr_b")];
        append_members(&mut rows, vec![member("usr_b"), member("usr_c")]);
        assert_eq!(rows, [member("usr_a"), member("usr_b"), member("usr_c")]);
    }
}
