//! Reading the lists, the game's group order and what the page remembers.

use serde_json::{Value, json};
use vrcx_0_contracts::ConfigWriteEntry;
use vrcx_0_host_desktop::host_capabilities::current_host_capabilities;

use super::{GroupRow, Kind, Room, Section};
use crate::features::groups::host::{self, group_call};
use crate::state::State;
use crate::store::Load;

fn rows(body: Value) -> Vec<GroupRow> {
    host::list(body, "groups").iter().filter_map(GroupRow::of).collect()
}

/// Starts over for another account, then reads what is not there yet.
pub fn open(s: &mut State) {
    let me = s.store.me().to_owned();
    if s.features.groups.mine.owner != me {
        let generation = s.features.groups.mine.generation + 1;
        let open = s.features.groups.mine.open;
        s.features.groups.mine = super::Mine { owner: me, generation, open, ..Default::default() };
    }
    preferences(s);
    if !matches!(s.features.groups.mine.load, Load::Loading) {
        reload(s);
    }
}

fn preferences(s: &mut State) {
    s.backend.blocking(
        "config_get",
        |host| Ok::<_, String>(Section::ALL.map(|it| host.config_bool(it.config_key(), it != Section::Blocked))),
        |s, result, _| match result {
            Ok(open) => s.features.groups.mine.open = open,
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn toggle_section(s: &mut State, section: Section) {
    let open = !s.features.groups.mine.is_open(section);
    s.features.groups.mine.open[section as usize] = open;
    let entry = ConfigWriteEntry { key: vrcx_0_contracts::resolve_config_key(section.config_key()), value: open.to_string() };
    s.backend.blocking(
        "config_set_values",
        move |host| host.config_set_values(vec![entry]),
        |s, result, _| {
            if let Err(error) = result {
                s.ui.toasts.error(error);
            }
        },
    );
}

pub fn reload(s: &mut State) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let mine = &mut s.features.groups.mine;
    mine.generation += 1;
    let generation = mine.generation;
    mine.load = Load::Loading;
    mine.waiting = if mine.groups.is_empty() || mine.waiting > 0 { Kind::ALL.len() } else { 0 };
    group_call!(s, user_groups, json!({ "userId": me }), move |s, result: Result<Value, String>, _| {
        let mine = &mut s.features.groups.mine;
        if mine.generation != generation {
            return;
        }
        match result {
            Ok(body) => {
                mine.groups = rows(body);
                mine.load = Load::Ready;
            }
            Err(error) if mine.groups.is_empty() => mine.load = Load::Failed(error),
            Err(error) => {
                mine.load = Load::Ready;
                s.ui.toasts.error(error);
            }
        }
    });
    for kind in Kind::ALL {
        let input = json!({ "userId": me, "status": kind.status() });
        group_call!(s, membership_list, input, move |s, result: Result<Value, String>, _| {
            if s.features.groups.mine.generation != generation {
                return;
            }
            s.features.groups.mine.waiting = s.features.groups.mine.waiting.saturating_sub(1);
            match result {
                Ok(body) => *s.features.groups.mine.list(kind) = rows(body),
                Err(error) => s.ui.toasts.error(crate::i18n::labelled(crate::i18n::display("view.my_groups.membership_load_failed"), &error)),
            }
        });
    }
    instances(s, generation);
    order(s);
}

/// The open rooms of the user's groups.
fn instances(s: &mut State, generation: u64) {
    let input = json!({ "userId": s.store.me() });
    group_call!(s, user_instances, input, move |s, result: Result<Value, String>, _| {
        if s.features.groups.mine.generation != generation {
            return;
        }
        match result {
            Ok(body) => s.features.groups.mine.instances = open_rooms(body),
            Err(error) => s.ui.toasts.error(error),
        }
    });
}

/// Every open room of the user's groups.
pub fn open_rooms(body: Value) -> Vec<Room> {
    host::list(body, "instances")
        .iter()
        .filter_map(|row| {
            let world = &row["world"];
            let mut location = host::str_of(row, "location").to_owned();
            if location.is_empty() {
                let (world_id, instance) = (host::str_of(world, "id"), host::str_of(row, "instanceId"));
                if world_id.is_empty() || instance.is_empty() {
                    return None;
                }
                location = format!("{world_id}:{instance}");
            }
            let mut group_id = host::first(row, &["ownerId", "groupId"]).to_owned();
            if !group_id.starts_with("grp_") {
                group_id = crate::location::parse_location(&location).group_id?.to_string();
            }
            let count = |key: &str| row[key].as_i64().unwrap_or(0);
            Some(Room {
                group_id,
                location,
                world: host::str_of(world, "name").to_owned(),
                people: count("memberCount").max(count("userCount")),
            })
        })
        .collect()
}

pub fn order(s: &mut State) {
    let status = current_host_capabilities().registry_prefs;
    if !status.available {
        s.features.groups.mine.order_unavailable = Some(status.reason.unwrap_or_else(|| {
            crate::i18n::display("view.my_groups.order_unavailable_reason_fallback")
        }));
        return;
    }
    s.features.groups.mine.order_unavailable = None;
    s.backend.blocking(
        "app__vrchat_group_order_get",
        |host| {
            let scope = host.require_active_scope("Reading the in-game group order").map_err(|e| e.to_string())?;
            vrcx_0_host_desktop::vrchat_registry::get_group_order(&scope.current_user_id)
                .map_err(|error| error.to_string())
        },
        // A registry the game has not written yet reads as no order.
        |s, result: Result<Vec<String>, String>, _| {
            s.features.groups.mine.order = result.unwrap_or_default();
        },
    );
}

/// Writes a new order; the old one comes back when the game refuses it.
pub fn save_order(s: &mut State, next: Vec<String>) {
    let mine = &mut s.features.groups.mine;
    let previous = std::mem::replace(&mut mine.order, next.clone());
    mine.order_saving = true;
    s.backend.blocking(
        "app__vrchat_group_order_set",
        move |host| {
            let scope = host.require_active_scope("Saving the in-game group order").map_err(|e| e.to_string())?;
            vrcx_0_host_desktop::vrchat_registry::set_group_order(&scope.current_user_id, &next)
                .map(drop)
                .map_err(|error| error.to_string())
        },
        move |s, result: Result<(), String>, _| {
            s.features.groups.mine.order_saving = false;
            if let Err(error) = result {
                s.features.groups.mine.order = previous;
                s.ui.toasts.error(crate::i18n::labelled(crate::i18n::display("view.my_groups.order_save_failed"), &error));
            }
        },
    );
}

/// Moves a group `steps` places in the game's order.
pub fn shift(s: &mut State, id: &str, steps: i64) {
    let mine = &s.features.groups.mine;
    if !mine.can_reorder() || mine.order_saving {
        return;
    }
    let order = mine.full_order();
    let Some(from) = order.iter().position(|it| it == id) else {
        return;
    };
    let to = (from as i64 + steps).clamp(0, order.len() as i64 - 1) as usize;
    if let Some(next) = crate::groups::move_group_in_order(&order, id, to) {
        save_order(s, next);
    }
}
