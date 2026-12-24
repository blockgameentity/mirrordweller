//! A world's tab: every instance of it that is open or that a friend is in.

use std::rc::Rc;
use std::time::{Duration, Instant};

use rune::{El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::Kit;
use serde_json::{Value, json};
use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::location::parse_location;
use crate::shell::slice::{self, Context, Shell, Target};
use crate::state::State;
use crate::store::Friend;
use crate::ui::{self, icons};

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

fn visited(sh: &Shell, location: &str) -> Option<String> {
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

fn cover(s: &State, k: &Kit, url: &str) -> El {
    match s.ui.images.get(&s.backend, url, 44.0) {
        Some(pixels) => el().size(44.0, 32.0).radius(6.0).pixels_fit(&pixels, rune::SurfaceFit::Fill),
        None => el()
            .size(44.0, 32.0)
            .radius(6.0)
            .fill(k.c.surface_raised)
            .center()
            .child(icon(&icons::DOOR_OPEN, 14.0).color(k.c.icon_muted)),
    }
}

/// Up to three faces and how many more.
fn faces(s: &State, k: &Kit, ids: &[String]) -> Option<El> {
    let friends: Vec<&Friend> =
        ids.iter().filter_map(|id| s.store.roster.friends.get(id)).collect();
    if friends.is_empty() {
        return None;
    }
    let names = friends.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ");
    Some(
        row()
            .key(format!("faces-{names}"))
            .label(names.clone())
            .help(names)
            .gap(2.0)
            .items_center()
            .flex_wrap()
            .children(friends.iter().map(|f| ui::avatar(s, k, f, 18.0))),
    )
}

fn draw(s: &State, k: &Kit, world_id: &str, room: &Room) -> El {
    let parsed = parse_location(&room.location);
    let group = parsed.group_id.clone().unwrap_or_default();
    let access = crate::accesstype::AccessType::parse(&parsed.access_type_name)
        .map_or_else(|| parsed.access_type_name.clone(), |it| it.label().to_owned());
    let (world_name, image, heading, detail) = slice::read(s, |sh| {
        let world = sh.rooms.get(world_id);
        let field = |key: &str| {
            world.and_then(|w| w[key].as_str()).unwrap_or_default().to_owned()
        };
        let population = sh.population.get(&room.location);
        let users = room.occupants.or_else(|| population.and_then(|p| p.users));
        let capacity = population
            .filter(|p| room.occupants.is_none() && p.capacity > 0)
            .map(|p| p.capacity)
            .or_else(|| world.and_then(|w| w["capacity"].as_u64()))
            .filter(|n| *n > 0);
        let show = |n: Option<u64>| n.map_or_else(|| "?".to_owned(), |n| n.to_string());
        let group_name = sh.group_names.get(&group).cloned();
        let mut detail = vec![format!("{}/{}", show(users), show(capacity))];
        if !parsed.region.is_empty() {
            detail.push(parsed.region.to_uppercase());
        }
        if group_name.is_some() {
            detail.push(access.clone());
        }
        detail.push(format!("#{}", parsed.instance_name));
        if !room.current {
            detail.extend(visited(sh, &room.location));
        }
        let image = match field("thumbnailImageUrl") {
            url if url.is_empty() => field("imageUrl"),
            url => url,
        };
        (field("name"), image, group_name.unwrap_or_else(|| access.clone()), detail.join(" · "))
    });
    let (world, title) = (world_id.to_owned(), world_name);
    let menu = room.location.clone();
    let current = room.current;
    row()
        .key(format!("room-{}", room.location))
        .role("button")
        .label(format!("{heading}, {detail}"))
        .w_full()
        .h(48.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::World, &world, &title, tx);
        })
        .on_secondary_press(move |s: &mut State, at, _tx| {
            let target = Target::Instance(menu.clone());
            slice::edit(s, |sh| sh.context = Some(Context { target, at }));
        })
        .child(cover(s, k, &image))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .children(current.then(|| {
                            icon(&icons::MAP_PINNED, 12.0).color(k.c.text_accent)
                        }))
                        .child(text(heading).font(k.ty.ui_medium).color(k.c.text_base).truncate()),
                )
                .child(text(detail).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
        .children(faces(s, k, &room.friends))
}

fn message(k: &Kit, words: String) -> El {
    row()
        .key("message")
        .w_full()
        .padding(12.0)
        .justify_center()
        .child(text(words).font(k.ty.ui).color(k.c.text_muted).wrap())
        .child(spacer())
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
        return message(k, words);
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
        .scroll(ScrollSpec::default())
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
                    move |s: &State, i| built.get(i).map_or_else(el, |room| draw(s, &kit, &world, room)),
                )
                .virtual_rows_version(version),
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
