//! Group roles of everyone here: which group to ask about, and the answers.

use std::collections::{HashMap, HashSet};

use rune::{El, Tx};
use rune_kit::{Combobox, ComboboxOption, ComboboxState, IconButton, IconButtonVariant, Kit};
use serde_json::Value;

use super::layout;
use crate::features::now::{groups as cache, parts};
use crate::i18n::display;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::icons;

const AUTO: &str = "auto";

#[derive(Debug, Clone, Default)]
pub struct Roles {
    /// A chosen group id; empty follows the instance's group.
    pub selected: String,
    /// The group `members` is about.
    pub group: String,
    /// Role ids by user; `None` is someone outside the group.
    pub members: HashMap<String, Option<Vec<String>>>,
    asked: HashSet<String>,
    /// My groups, asked for when the picker is first opened.
    mine: Option<Vec<(String, String)>>,
    pub combo: ComboboxState,
}

pub fn active(s: &State) -> bool {
    !s.features.now.players.layout.table.is_column_hidden(layout::ROLES)
}

fn instance_group(s: &State) -> String {
    parse_location(&s.features.now.players.location).group_id.unwrap_or_default()
}

pub fn group_id(s: &State) -> String {
    let selected = &s.features.now.players.groups.selected;
    if selected.is_empty() { instance_group(s) } else { selected.clone() }
}

/// Looks up the group and every player not asked about yet.
pub fn members(s: &mut State) {
    let group = group_id(s);
    if !active(s) || group.is_empty() {
        return;
    }
    if !s.features.now.info.groups.contains_key(&group) {
        cache::load(s, group.clone());
    }
    let roles = &mut s.features.now.players.groups;
    if roles.group != group {
        roles.group.clone_from(&group);
        roles.members.clear();
        roles.asked.clear();
    }
    let wanted: Vec<String> = s
        .features
        .now
        .players
        .players
        .iter()
        .map(|player| player.user_id.clone())
        .filter(|id| !id.is_empty() && !s.features.now.players.groups.asked.contains(id))
        .collect();
    for user in wanted {
        s.features.now.players.groups.asked.insert(user.clone());
        let input = serde_json::json!({ "groupId": group, "userId": user });
        let group = group.clone();
        s.backend.call(
            "app__vrchat_group_member_role_ids_get",
            move |host| async move {
                let input = serde_json::from_value(input).map_err(|error| error.to_string())?;
                host.groups().member_role_ids(input).await.map_err(|error| error.to_string())
            },
            move |s, result, _| {
                let roles = &mut s.features.now.players.groups;
                if let Ok(ids) = result {
                    if roles.group == group {
                        roles.members.insert(user, ids);
                    }
                }
            },
        );
    }
}

/// `playerGroupRoles`: a player's role names in the group's order, with the
/// lowest order for sorting. `None` while unknown or not a member.
pub fn of(s: &State, user_id: &str) -> Option<(Vec<String>, Option<i64>)> {
    let roles = &s.features.now.players.groups;
    let group = s.features.now.info.groups.get(&roles.group)?.as_ref()?;
    let owned = roles.members.get(user_id)?.as_ref()?;
    let mut mine: Vec<_> = group
        .roles
        .iter()
        .filter(|(id, _, order)| owned.contains(id) || (group.owner_id == user_id && *order == Some(0)))
        .collect();
    mine.sort_by_key(|(_, _, order)| order.map_or(i64::MAX, i64::from));
    let order = if mine.is_empty() {
        Some(i64::MAX)
    } else {
        mine.iter().find_map(|(_, _, order)| order.map(i64::from))
    };
    Some((mine.into_iter().map(|(_, name, _)| name.clone()).collect(), order))
}

pub fn toggle(s: &mut State, _tx: &mut Tx) {
    let hidden = active(s);
    s.features.now.players.layout.table.set_column_hidden(layout::ROLES, hidden);
    layout::save(s);
    members(s);
}

fn refresh(s: &mut State) {
    let group = group_id(s);
    s.features.now.info.groups.remove(&group);
    let roles = &mut s.features.now.players.groups;
    roles.group.clear();
    roles.mine = None;
    members(s);
}

fn load_mine(s: &mut State) {
    if s.features.now.players.groups.mine.is_some() {
        return;
    }
    s.features.now.players.groups.mine = Some(Vec::new());
    let me = s.store.me().to_owned();
    s.backend.call(
        "app__vrchat_group_user_groups_get",
        move |host| async move {
            let input = serde_json::from_value(serde_json::json!({ "userId": me }))
                .map_err(|error| error.to_string())?;
            let response = host.groups().user_groups(input).await.map_err(|error| error.to_string())?;
            if !(200..300).contains(&response.status) {
                return Err(format!("group list answered {}", response.status));
            }
            serde_json::from_str::<Vec<Value>>(&response.data).map_err(|error| error.to_string())
        },
        |s, result, _| match result {
            Ok(rows) => {
                let text = |row: &Value, key: &str| {
                    row.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
                };
                let mut mine: Vec<(String, String)> = rows
                    .iter()
                    .map(|row| {
                        let id = Some(text(row, "groupId"))
                            .filter(|id| !id.is_empty())
                            .unwrap_or_else(|| text(row, "id"));
                        (id, text(row, "name"))
                    })
                    .filter(|(id, _)| !id.is_empty())
                    .collect();
                mine.sort_by_key(|(_, name)| name.to_lowercase());
                s.features.now.players.groups.mine = Some(mine);
            }
            Err(error) => {
                s.features.now.players.groups.mine = None;
                s.ui.toasts.error(error);
            }
        },
    );
}

fn options(s: &State) -> Vec<ComboboxOption> {
    let roles = &s.features.now.players.groups;
    let automatic = display("view.player_list.group_roles.automatic");
    let instance = s.features.now.info.groups.get(&instance_group(s)).and_then(Option::as_ref);
    let label = instance.map_or_else(|| automatic.clone(), |group| format!("{} · {automatic}", group.name));
    let mut options = vec![ComboboxOption::new(AUTO, label)];
    for (id, name) in roles.mine.iter().flatten() {
        options.push(ComboboxOption::new(id, if name.is_empty() { id } else { name }));
    }
    let typed = roles.combo.search().text.trim().to_owned();
    for id in [roles.selected.clone(), typed] {
        if id.starts_with("grp_") && !options.iter().any(|option| option.id == id) {
            options.push(ComboboxOption::new(&id, &id));
        }
    }
    options
}

/// The toolbar's role toggle and, while roles show, which group they are of.
pub fn controls(s: &State, k: &Kit, layer: &mut Vec<El>) -> Vec<El> {
    let label = display("table.playerList.groupRoles");
    let variant = if active(s) { IconButtonVariant::Neutral } else { IconButtonVariant::GhostMuted };
    let mut out = vec![IconButton::new(&icons::SHIELD_CHECK)
        .variant(variant)
        .label(label.clone())
        .help(label)
        .on_press_tx(toggle)
        .build(k)
        .key("players-roles")];
    if !active(s) {
        return out;
    }
    let roles = &s.features.now.players.groups;
    let selected = if roles.selected.is_empty() { AUTO } else { &roles.selected };
    let options = options(s);
    out.push(
        Combobox::new("players-group", &roles.combo, &options, |s: &mut State| {
            load_mine(s);
            &mut s.features.now.players.groups.combo
        })
        .label(display("view.player_list.group_roles.group"))
        .search_placeholder(display("view.player_list.group_roles.placeholder"))
        .empty_message(display("view.player_list.group_roles.placeholder"))
        .current(Some(selected))
        .width(280.0)
        .on_choose(|s: &mut State, id, _| {
            s.features.now.players.groups.selected =
                if id == AUTO { String::new() } else { id.to_owned() };
            members(s);
        })
        .build(k, layer),
    );
    if !group_id(s).is_empty() {
        let label = display("view.player_list.group_roles.refresh");
        out.push(parts::icon_button(k, "players-roles-refresh", &icons::REFRESH_CW, &label, |s, _| {
            refresh(s);
        }));
    }
    out
}
