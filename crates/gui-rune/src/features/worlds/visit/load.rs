//! Reading a visit: the players, the avatars worn, the world and the names.

use serde_json::{Value, json};
use vrcx_0_contracts::AvatarWearSegment;
use vrcx_0_contracts::game_log_query::{GameLogQuery, GameLogQueryOutput};
use vrcx_0_runtime_host_desktop::local_data::AvatarGetInput;

use super::super::util;
use super::model::{self, Event, Player, Stay, Visit};
use super::{Details, Place};
use crate::backend::Host;
use crate::features::invites::{current_location, field, vrchat_json};
use crate::state::State;
use crate::store::Load;

/// The details of `visit`, still to be read. Keep them where [`Place`] finds
/// them, then call [`load`].
pub(crate) fn start(s: &mut State, visit: Visit, previous: Option<&Details>) -> Details {
    s.features.worlds.room.seq += 1;
    Details {
        seq: s.features.worlds.room.seq,
        timeline: previous.is_some_and(|d| d.timeline && d.visit.same(&visit)),
        names: previous.map(|d| d.names.clone()).unwrap_or_default(),
        load: Load::Loading,
        visit,
        ..Details::default()
    }
}

struct Loaded {
    players: Vec<Player>,
    stays: Vec<Stay>,
    avatars: Vec<AvatarWearSegment>,
}

/// The avatar still on is only written down when it is taken off.
#[derive(Default)]
struct Wearing {
    id: String,
    thumbnail: String,
}

fn read(host: &Host, me: String, visit: &Visit, ongoing: Option<Wearing>) -> Result<Loaded, String> {
    let ask = |query: GameLogQuery| {
        host.local_data().game_log_query(query).map_err(|error| error.to_string())
    };
    let location = visit.location.clone();
    let events = match ask(GameLogQuery::PlayersFromInstanceRows { location: location.clone() })? {
        GameLogQueryOutput::PlayersFromInstanceRows(rows) => rows
            .into_iter()
            .map(|row| Event {
                row_id: row.row_id,
                at_ms: util::ms(&row.created_at),
                name: row.display_name.trim().to_owned(),
                user_id: row.user_id.trim().to_owned(),
                time: row.time,
                kind: row.r#type,
            })
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let rows = match ask(GameLogQuery::PlayerDetailFromInstance { location })? {
        GameLogQueryOutput::PlayerDetailFromInstance(rows) => rows
            .into_iter()
            .map(|row| (util::ms(&row.created_at), row.display_name, row.user_id, row.time))
            .collect(),
        _ => Vec::new(),
    };
    let window = model::window(visit);
    let mut avatars = Vec::new();
    if let Some((start, end)) = window.filter(|_| !me.is_empty()) {
        let end = if ongoing.is_some() { chrono::Utc::now().timestamp_millis() } else { end };
        avatars = host
            .local_data()
            .avatar_wear_segments(me.clone(), start, end)
            .map_err(|error| error.to_string())?;
        if let Some(now) = ongoing {
            add_current(&mut avatars, now, start);
        }
        // Each lasts until the next one; the first from arrival.
        for i in 0..avatars.len() {
            avatars[i].ended_at_ms = avatars.get(i + 1).map_or(end, |next| next.started_at_ms);
        }
        if let Some(first) = avatars.first_mut() {
            first.started_at_ms = start;
        }
    }
    Ok(Loaded { players: model::players(&events), stays: model::stays(&rows, window, &me), avatars })
}


fn add_current(avatars: &mut Vec<AvatarWearSegment>, now: Wearing, start: i64) {
    if now.id.is_empty() || avatars.last().is_some_and(|last| last.avatar_id == now.id) {
        return;
    }
    let from = avatars.last().map_or(start, |last| last.ended_at_ms);
    avatars.push(AvatarWearSegment {
        avatar_id: now.id,
        name: String::new(),
        image_url: String::new(),
        thumbnail_image_url: now.thumbnail,
        started_at_ms: from,
        ended_at_ms: from,
    });
}

/// Reads what [`start`] left to read.
pub(crate) fn load(s: &mut State, place: Place) {
    let me = s.store.me().to_owned();
    let here = current_location(s);
    let running = s.store.connection.game_running;
    let user = s.store.session.as_ref().map(|session| session.user.clone()).unwrap_or_default();
    let Some(details) = (place.get_mut)(s) else { return };
    details.load = Load::Loading;
    let (seq, visit) = (details.seq, details.visit.clone());
    let ongoing = (running
        && here == visit.location
        && model::window(&visit).is_some_and(|(a, b)| b <= a))
    .then(|| {
        let text = |key: &str| user.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        Wearing { id: text("currentAvatar"), thumbnail: text("currentAvatarThumbnailImageUrl") }
    });
    world(s, place, seq, &visit);
    creator(s, place, seq, &visit);
    s.backend.blocking(
        "app__game_log_query",
        move |host| read(host, me, &visit, ongoing),
        move |s, result, _tx| {
            let Some(details) = current(s, place, seq) else { return };
            match result {
                Ok(loaded) => {
                    details.load = Load::Ready;
                    details.players = loaded.players;
                    details.stays = loaded.stays;
                    details.avatars = loaded.avatars;
                    let unnamed: Vec<String> = details
                        .players
                        .iter()
                        .filter(|p| !p.user_id.is_empty())
                        .filter(|p| p.name.is_empty() || p.name == p.user_id)
                        .map(|p| p.user_id.clone())
                        .take(50)
                        .collect();
                    let mut unseen: Vec<String> = Vec::new();
                    for worn in &details.avatars {
                        let known = !worn.name.is_empty() && !picture_of(worn).is_empty();
                        if !known && !unseen.contains(&worn.avatar_id) && unseen.len() < 12 {
                            unseen.push(worn.avatar_id.clone());
                        }
                    }
                    for id in unnamed {
                        name(s, place, seq, false, id);
                    }
                    for id in unseen {
                        avatar(s, place, seq, id);
                    }
                }
                Err(error) => details.load = Load::Failed(error),
            }
        },
    );
}

fn current(s: &mut State, place: Place, seq: u64) -> Option<&mut Details> {
    (place.get_mut)(s).filter(|details| details.seq == seq)
}

fn creator(s: &mut State, place: Place, seq: u64, visit: &Visit) {
    match visit.owner() {
        Some((true, id)) if visit.group_name.is_empty() => name(s, place, seq, true, id),
        Some((false, id)) => name(s, place, seq, false, id),
        _ => {}
    }
}

fn world(s: &mut State, place: Place, seq: u64, visit: &Visit) {
    let id = crate::location::parse_location(&visit.location).world_id;
    if !id.starts_with("wrld_") {
        return;
    }
    s.backend.call(
        "app__vrchat_world_get",
        move |host| async move {
            let input = serde_json::from_value(json!({ "worldId": id }))
                .map_err(|error| error.to_string())?;
            vrchat_json(host.local_data().world_get(input).await)
        },
        move |s, result, _tx| {
            // Without it the logged name and no picture will do.
            if let (Some(details), Ok(world)) = (current(s, place, seq), result) {
                details.world_name = field(&world, "name");
                details.thumbnail = field(&world, "thumbnailImageUrl");
            }
        },
    );
}

pub(super) fn picture_of(worn: &AvatarWearSegment) -> &str {
    if worn.thumbnail_image_url.is_empty() { &worn.image_url } else { &worn.thumbnail_image_url }
}

/// Looks up a worn avatar that was never opened here, so nothing is stored of it.
fn avatar(s: &mut State, place: Place, seq: u64, id: String) {
    let input = AvatarGetInput { avatar_id: id.clone(), full: false, fresh: false };
    s.backend.call(
        "avatar_get",
        move |host| async move {
            let found = host.local_data().avatar_get(input).await.map_err(|error| error.to_string())?;
            serde_json::to_value(found).map_err(|error| error.to_string())
        },
        move |s, result: Result<Value, String>, _tx| {
            // One that was deleted or is somebody's own stays without a name.
            let (Some(details), Ok(found)) = (current(s, place, seq), result) else { return };
            for worn in details.avatars.iter_mut().filter(|worn| worn.avatar_id == id) {
                for (kept, key) in [
                    (&mut worn.name, "name"),
                    (&mut worn.thumbnail_image_url, "thumbnailImageUrl"),
                    (&mut worn.image_url, "imageUrl"),
                ] {
                    let told = field(&found, key);
                    if !told.is_empty() {
                        *kept = told;
                    }
                }
            }
        },
    );
}

/// What a worn avatar is called.
pub(super) fn avatar_name(worn: &AvatarWearSegment) -> String {
    if worn.name.is_empty() { crate::i18n::display("dialog.user.info.unknown_avatar") } else { worn.name.clone() }
}

/// Asks VRChat for a name not already known.
fn name(s: &mut State, place: Place, seq: u64, group: bool, id: String) {
    let known = (place.get)(s).is_none_or(|d| d.names.contains_key(&id) || (!group && d.name_of(s, &id) != id));
    if known {
        return;
    }
    let asked = id.clone();
    s.backend.call(
        if group { "app__vrchat_group_get" } else { "app__vrchat_user_profile_get" },
        move |host| async move {
            let (response, key) = if group {
                let input = serde_json::from_value(json!({ "groupId": asked }))
                    .map_err(|error| error.to_string())?;
                (host.groups().get(input).await.map_err(|error| error.to_string()), "name")
            } else {
                let response = host.vrchat_remote().user_profile(asked, false).await;
                (response.map_err(|error| error.to_string()), "displayName")
            };
            vrchat_json(response).map(|json| field(&json, key))
        },
        move |s, result, _tx| {
            // A name that cannot be had leaves the id showing.
            if let (Some(details), Ok(name)) = (current(s, place, seq), result) {
                if !name.is_empty() {
                    details.names.insert(id, name);
                }
            }
        },
    );
}
