//! A world's tab: every instance of it that is open or that a friend is in.

use std::rc::Rc;
use std::time::{Duration, Instant};

use rune::{El, col, el};
use rune_kit::Kit;
use serde_json::{Value, json};
use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use crate::ui::ScrollList as _;
use crate::i18n;
use crate::location::parse_location;
use crate::shell::slice::{self, Shell};
use crate::state::State;
use crate::store::Friend;

/// How often an open world's instances are read again.
const REFRESH: Duration = Duration::from_secs(300);
/// A tab opened again sooner than this shows what it has.
const THROTTLE: Duration = Duration::from_secs(60);
/// How long "visited" is worth saying.
const VISITED_FOR_MS: i64 = 3 * 3_600_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub location: String,
    pub occupants: Option<u64>,
    /// Ids of the friends inside.
    pub friends: Vec<String>,
    pub current: bool,
}

fn instance_key(location: &str, world: &str) -> Option<String> {
    let parsed = parse_location(location);
    (parsed.is_real_instance && !parsed.instance_id.is_empty() && parsed.world_id == world)
        .then(|| format!("{}:{}", parsed.world_id, parsed.instance_id))
}

/// `(instance id, people)` as the world profile lists them.
fn listed<'a>(world_id: &'a str, world: &'a Value) -> impl Iterator<Item = (String, Option<u64>)> + 'a {
    world["instances"].as_array().into_iter().flatten().filter_map(move |entry| {
        let id = entry.get(0).and_then(Value::as_str)?;
        Some((format!("{world_id}:{id}"), entry.get(1).and_then(Value::as_u64)))
    })
}

/// Instances whose head count has to be asked for one by one.
pub fn uncounted(world_id: &str, world: &Value) -> Vec<String> {
    listed(world_id, world).filter(|(_, n)| n.is_none()).map(|(tag, _)| tag).collect()
}

/// Fullest first, unknown counts last.
pub fn arrange(
    world_id: &str,
    world: Option<&Value>,
    friends: &[(&str, &str)],
    current: &str,
) -> Vec<Room> {
    let mut rooms: Vec<(String, Room)> = Vec::new();
    let mut ensure = |key: String, location: &str, apply: &dyn Fn(&mut Room)| {
        let at = rooms.iter().position(|(k, _)| *k == key).unwrap_or_else(|| {
            let room = Room {
                location: location.to_owned(),
                occupants: None,
                friends: Vec::new(),
                current: false,
            };
            rooms.push((key, room));
            rooms.len() - 1
        });
        apply(&mut rooms[at].1);
    };
    for (location, people) in world.into_iter().flat_map(|w| listed(world_id, w)) {
        if let Some(key) = instance_key(&location, world_id) {
            ensure(key, &location, &|room| room.occupants = people);
        }
    }
    for (id, location) in friends {
        if let Some(key) = instance_key(location, world_id) {
            ensure(key, location, &|room| room.friends.push((*id).to_owned()));
        }
    }
    if let Some(key) = instance_key(current, world_id) {
        ensure(key, current, &|room| room.current = true);
    }
    let mut rooms: Vec<Room> = rooms.into_iter().map(|(_, room)| room).collect();
    rooms.sort_by(|a, b| {
        a.occupants
            .is_none()
            .cmp(&b.occupants.is_none())
            .then_with(|| b.occupants.cmp(&a.occupants))
            .then_with(|| b.friends.len().cmp(&a.friends.len()))
            .then_with(|| a.location.cmp(&b.location))
    });
    rooms
}

/// The rooms of one world, from what is loaded.
pub fn of(s: &State, sh: &Shell, world_id: &str) -> Vec<Room> {
    let friends: Vec<(&str, &str)> = s
        .store
        .roster
        .friends
        .values()
        .filter_map(|f: &Friend| Some((f.id.as_str(), f.instance()?)))
        .collect();
    let current = super::facts::game_location(s, sh);
    arrange(world_id, sh.rooms.get(world_id), &friends, &current)
}

/// Fetches the world when its tab is showing and what is held is old.
pub fn refresh(s: &mut State, world_id: &str, opened: bool) {
    let limit = if opened { THROTTLE } else { REFRESH };
    let recent = slice::read(s, |sh| {
        sh.rooms_asked.get(world_id).is_some_and(|at| at.elapsed() < limit)
    });
    if recent || world_id.is_empty() {
        return;
    }
    let id = world_id.to_owned();
    slice::edit(s, |sh| {
        sh.rooms_asked.insert(id.clone(), Instant::now());
    });
    let requested = id.clone();
    s.backend.call(
        "app__world_get",
        move |host| async move {
            let input = WorldGetInput { world_id: requested, force: false, full: true };
            host.local_data().world_get(input).await
        },
        move |s, result, _tx| {
            let world = result
                .ok()
                .filter(|response| response.status < 400)
                .and_then(|response| serde_json::from_str::<Value>(&response.data).ok());
            let mut groups = Vec::new();
            slice::edit(s, |sh| match world {
                Some(world) => {
                    const MAX_ROOMS: usize = 256;
                    sh.rooms_failed.remove(&id);
                    groups.extend(group_ids(&id, &world));
                    if sh.rooms.len() >= MAX_ROOMS && !sh.rooms.contains_key(&id) {
                        sh.rooms.clear();
                    }
                    sh.rooms.insert(id, world);
                }
                None => {
                    sh.rooms_failed.insert(id);
                }
            });
            super::groups_data::name_groups(s, groups);
        },
    );
    load_joins(s);
}

fn group_ids(world_id: &str, world: &Value) -> Vec<String> {
    let mut ids: Vec<String> = listed(world_id, world)
        .filter_map(|(tag, _)| parse_location(&tag).group_id)
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

fn load_joins(s: &mut State) {
    let account = s.store.me().to_owned();
    let since = (chrono::Utc::now() - chrono::Duration::milliseconds(VISITED_FOR_MS))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    s.backend.blocking(
        "app__game_log_query",
        move |host| {
            let query = serde_json::from_value(json!({
                "kind": "instanceJoinHistory",
                "params": { "userId": account, "createdAt": since },
            }))
            .map_err(|error| error.to_string())?;
            let answer = host.local_data().game_log_query(query).map_err(|e| e.to_string())?;
            serde_json::to_value(answer).map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(answer) => {
                for row in answer["value"].as_array().into_iter().flatten() {
                    let location = row["location"].as_str().unwrap_or_default();
                    let at = row["created_at"]
                        .as_str()
                        .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok());
                    let Some(at) = at else { continue };
                    let location = location.to_owned();
                    slice::edit(s, |sh| {
                        let last = sh.joins.entry(location).or_default();
                        *last = (*last).max(at.timestamp_millis());
                    });
                }
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub(super) fn visited(sh: &Shell, location: &str) -> Option<String> {
    let ago = crate::shell::sync::now_ms() - sh.joins.get(location)?;
    if !(0..=VISITED_FOR_MS).contains(&ago) {
        return None;
    }
    let hours = ago / 3_600_000;
    Some(if hours == 0 {
        i18n::plural("side_panel.visited_minutes_ago", (ago / 60_000).max(1) as usize)
    } else {
        i18n::plural("side_panel.visited_hours_ago", hours as usize)
    })
}

struct RoomsCache {
    version: u64,
    world_id: String,
    sh_rev: u64,
    roster_rev: u64,
    roster_len: usize,
    query: String,
    rooms: Rc<Vec<Room>>,
    loaded: bool,
    failed: bool,
}

thread_local! {
    static ROOMS_CACHE: std::cell::RefCell<(u64, Option<RoomsCache>)> =
        const { std::cell::RefCell::new((0, None)) };
}

fn cached_rooms(s: &State, world_id: &str) -> (u64, Rc<Vec<Room>>, bool, bool) {
    let sh_rev = slice::read(s, |sh| sh.rev);
    let roster_rev = s.store.roster.revision;
    let roster_len = s.store.roster.friends.len();
    let raw_query = s.side_panel_filter.text.as_str();
    ROOMS_CACHE.with(|cell| {
        let mut guard = cell.borrow_mut();
        if let Some(cached) = guard.1.as_ref() {
            if cached.sh_rev == sh_rev
                && cached.roster_rev == roster_rev
                && cached.roster_len == roster_len
                && cached.world_id == world_id
                && cached.query == raw_query
            {
                return (cached.version, Rc::clone(&cached.rooms), cached.loaded, cached.failed);
            }
        }
        guard.0 = guard.0.wrapping_add(1);
        let version = guard.0;
        let query = raw_query.trim().to_lowercase();
        let (mut rooms, loaded, failed) = slice::read(s, |sh| {
            (of(s, sh, world_id), sh.rooms.contains_key(world_id), sh.rooms_failed.contains(world_id))
        });
        if !query.is_empty() {
            rooms.retain(|room| {
                parse_location(&room.location).instance_name.to_lowercase().contains(&query)
                    || room.friends.iter().any(|id| {
                        s.store
                            .roster
                            .friends
                            .get(id)
                            .is_some_and(|f| f.name.to_lowercase().contains(&query))
                    })
            });
        }
        let rooms = Rc::new(rooms);
        guard.1 = Some(RoomsCache {
            version,
            world_id: world_id.to_owned(),
            sh_rev,
            roster_rev,
            roster_len,
            query: raw_query.to_owned(),
            rooms: Rc::clone(&rooms),
            loaded,
            failed,
        });
        (version, rooms, loaded, failed)
    })
}

/// The tab of one world.
pub fn list(s: &State, k: &Kit, world_id: &str) -> El {
    let (rooms_ver, rooms, loaded, failed) = cached_rooms(s, world_id);
    let has_query = !s.side_panel_filter.text.trim().is_empty();
    if rooms.is_empty() {
        let words = if has_query {
            i18n::display("side_panel.filter_no_results")
        } else if failed && !loaded {
            i18n::display("component.world_rooms_sidebar.failed")
        } else if loaded {
            i18n::display("component.world_rooms_sidebar.empty")
        } else {
            i18n::t("ui.shell.loading", "Loading…")
        };
        return super::rooms_view::message(k, words);
    }
    let (keys, built, kit, world) =
        (Rc::clone(&rooms), Rc::clone(&rooms), k.clone(), world_id.to_owned());
    let version = (
        rooms_ver,
        s.ui.images.revision(),
        s.dark,
        s.zoom.to_bits(),
        s.store.closed.revision,
        i18n::language(),
    );
    col()
        .key(format!("rooms-{world_id}"))
        .w_full()
        .h_full()
        .scroll_list(&format!("rooms-{world_id}"))
        .child(
            col()
                .key("room-rows")
                .w_full()
                .px(4.0)
                .pb(8.0)
                .growth(rune::GrowthSpec::default())
                .focus_group()
                .virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL)
                .virtual_rows(
                    rooms.len(),
                    48.0,
                    move |_: &State, i| keys.get(i).map_or_else(String::new, |r| r.location.clone()).into(),
                    move |s: &State, i| built.get(i).map_or_else(el, |room| super::rooms_view::draw(s, &kit, &world, room)),
                )
                .virtual_rows_version((version, crate::i18n::moment::style())),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_merge_the_profile_friends_and_the_current_instance() {
        let world = json!({ "instances": [["1~region(eu)", 4], ["2~region(eu)", 9]] });
        let rooms = arrange(
            "wrld_a",
            Some(&world),
            &[("usr_1", "wrld_a:1~region(eu)"), ("usr_2", "wrld_b:9")],
            "wrld_a:3~region(us)",
        );
        let people: Vec<_> = rooms.iter().map(|r| (r.occupants, r.friends.len(), r.current)).collect();
        assert_eq!(people, [(Some(9), 0, false), (Some(4), 1, false), (None, 0, true)]);
    }
}
