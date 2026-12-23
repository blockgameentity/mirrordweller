//! The card that appears beside a friend the pointer rests on.

use std::time::Duration;

use rune::{Align, El, Side, col, row, text};
use rune_kit::{Kit, popover};
use serde_json::{Value, json};

use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::location::parse_location;
use crate::shell::slice::{self, Hover, HoverProfile};
use crate::state::State;
use crate::store::Friend;

const OPEN_DELAY: Duration = Duration::from_millis(500);
const CLOSE_DELAY: Duration = Duration::from_millis(200);

/// The pointer entered or left a friend's row.
pub fn change(s: &mut State, id: &str, key: &str, over: bool) {
    crate::shell::hovered(s, Entity::User, id, over);
    // Their profile is open beside it, and says all of this already.
    if over && s.dialog.active.as_ref().is_some_and(|it| it.entity_id == id) {
        return;
    }
    let (seq, open) = slice::edit(s, |sh| {
        sh.hover_seq += 1;
        let seq = sh.hover_seq;
        let shown = sh.hover.as_ref().is_some_and(|h| h.open && h.id == id);
        if over {
            sh.hover = Some(Hover { id: id.to_owned(), key: key.to_owned(), seq, open: shown });
        } else if let Some(hover) = sh.hover.as_mut().filter(|h| h.id == id) {
            hover.seq = seq;
        }
        (seq, shown)
    });
    if !over || !open {
        later(s, seq, over);
    }
}

/// What the card was about has been opened: the card would only cover it.
pub fn dismiss(s: &mut State) {
    slice::edit(s, |sh| {
        sh.hover_seq += 1;
        sh.hover = None;
    });
}

fn later(s: &mut State, seq: u64, open: bool) {
    let delay = if open { OPEN_DELAY } else { CLOSE_DELAY };
    s.backend.call(
        "shell_hover",
        move |_host| async move {
            tokio::time::sleep(delay).await;
            Ok::<_, String>(())
        },
        move |s, _result, _tx| {
            let id = slice::edit(s, |sh| {
                let current = sh.hover.as_ref().is_some_and(|h| h.seq == seq);
                if !current {
                    return None;
                }
                if !open {
                    sh.hover = None;
                    return None;
                }
                let hover = sh.hover.as_mut()?;
                hover.open = true;
                Some(hover.id.clone())
            });
            if let Some(id) = id {
                load(s, &id);
            }
        },
    );
}

/// The profile, memo, moderation and mutual friends the card adds to the roster.
fn load(s: &mut State, id: &str) {
    if slice::read(s, |sh| sh.profiles.contains_key(id)) {
        return;
    }
    slice::edit(s, |sh| sh.profiles.insert(id.to_owned(), HoverProfile::default()));
    let (user, owner) = (id.to_owned(), s.store.me().to_owned());
    let key = id.to_owned();
    s.backend.call(
        "app__vrchat_user_get",
        move |host| async move {
            let data = host.local_data();
            let memo = data.memo_get_user(user.clone()).ok().flatten().map(|m| m.memo);
            let moderation = serde_json::from_value(json!(owner))
                .ok()
                .and_then(|owner| data.local_moderation_get(owner, user.clone()).ok())
                .and_then(|row| serde_json::to_value(row).ok());
            let mutual = data
                .mutual_graph_snapshot_get(owner.clone())
                .ok()
                .and_then(|graph| serde_json::to_value(graph).ok());
            let profile = host
                .get_user_via_cache(user.clone(), false, false, Some(true))
                .await
                .ok()
                .filter(|response| response.status < 400)
                .and_then(|response| serde_json::from_str::<Value>(&response.data).ok());
            Ok::<_, String>((profile, memo, moderation, mutual, user))
        },
        move |s, result, _tx| {
            let Ok((profile, memo, moderation, mutual, user)) = result else {
                slice::edit(s, |sh| sh.profiles.remove(&key));
                return;
            };
            let moderation = moderation.unwrap_or_default();
            let flag = |name: &str| moderation.get(name).and_then(Value::as_bool) == Some(true);
            let mutuals = mutual_names(s, mutual.unwrap_or_default(), &user);
            let card = HoverProfile {
                profile: profile.unwrap_or_default(),
                memo: memo.unwrap_or_default(),
                blocked: flag("block"),
                muted: flag("mute"),
                avatar_hidden: flag("hideAvatar"),
                mutuals,
            };
            super::looks::want_worn(s, &card.profile);
            if let Some(friend) = s.store.roster.friends.get(&key) {
                let worn = Value::Object((*friend.extra).clone());
                super::looks::want_worn(s, &worn);
            }
            slice::edit(s, |sh| sh.profiles.insert(key, card));
        },
    );
}

fn mutual_names(s: &State, graph: Value, user: &str) -> Vec<String> {
    let links = graph.get("links").or_else(|| graph.get("snapshot")).cloned().unwrap_or_default();
    let ids: Vec<String> = match &links {
        Value::Array(rows) => rows
            .iter()
            .filter(|row| row["friendId"].as_str() == Some(user))
            .filter_map(|row| row["mutualId"].as_str().map(str::to_owned))
            .collect(),
        Value::Object(map) => map
            .get(user)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    ids.iter()
        .filter_map(|id| s.store.roster.friends.get(id))
        .map(|friend| friend.name.clone())
        .collect()
}

/// The friend, or somebody else as far as their profile tells.
fn person_of(s: &State, id: &str, profile: &Value) -> Option<Friend> {
    s.store.roster.friends.get(id).cloned().or_else(|| {
        profile.is_object().then(|| Friend::from_values(id, profile, None))
    })
}

/// Where they are and for how long; a public world opens on click.
fn place_line(k: &Kit, place: String, stay: Option<String>, location: String) -> Option<El> {
    if place.is_empty() {
        return None;
    }
    let words = match stay {
        Some(stay) => format!("{place} · {stay}"),
        None => place,
    };
    let line = text(words).font(k.ty.small).color(k.c.text_muted).wrap();
    let world = parse_location(&location).world_id;
    if !world.starts_with("wrld_") {
        return Some(line);
    }
    Some(
        row()
            .key("hover-world")
            .role("button")
            .label(i18n::display("user_hover_card.open_world"))
            .help(i18n::display("user_hover_card.open_world"))
            .focusable(true)
            .w_full()
            .on_press_tx(move |s: &mut State, tx| {
                slice::edit(s, |sh| sh.hover = None);
                crate::shell::inspect(s, Entity::World, &world, "", tx);
            })
            .child(line.w_full()),
    )
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some((hover, card, friend, (compact_place, location), since)) = slice::read(s, |sh| {
        let hover = sh.hover.clone().filter(|h| h.open)?;
        let card = sh.profiles.get(&hover.id).cloned().unwrap_or_default();
        let friend = person_of(s, &hover.id, &card.profile)?;
        let facts = super::facts::of(&friend, sh);
        let place = super::text::place(s, sh, &facts.location);
        let since = facts.since_ms;
        Some((hover.clone(), card, friend, (place, facts.location.clone()), since))
    }) else {
        return;
    };
    let field = |key: &str| {
        card.profile
            .get(key)
            .or_else(|| friend.extra.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let line = |value: String, color| {
        (!value.is_empty()).then(|| text(value).font(k.ty.small).color(color).wrap())
    };
    let joined = field("date_joined");
    let note = if card.memo.is_empty() { field("note") } else { card.memo.clone() };
    let standing = super::badges::Standing {
        myself: hover.id == s.store.me(),
        friend: s.store.roster.friends.contains_key(&hover.id),
        blocked: card.blocked,
        muted: card.muted,
        avatar_hidden: card.avatar_hidden,
    };
    let stay = since.map(|at| super::text::duration(crate::shell::sync::now_ms() - at));
    let (id, name) = (friend.id.clone(), friend.name.clone());
    let mutuals = card.mutuals.len();
    let body = col()
        .key("hover-card")
        .w(280.0)
        .padding(12.0)
        .gap(6.0)
        .child(
            row()
                .key("hover-open")
                .role("button")
                .label(friend.name.clone())
                .py(4.0)
                // An avatar frame reaches 6 px past the picture.
                .gap(12.0)
                .items_center()
                .on_press_tx(move |s: &mut State, tx| {
                    slice::edit(s, |sh| sh.hover = None);
                    crate::shell::inspect(s, Entity::User, &id, &name, tx);
                })
                .children(super::looks::card_nameplate(s, &friend))
                .child(super::looks::card_avatar(s, k, &friend, 40.0))
                .child(
                    col()
                        .grow(1.0)
                        .w(0.0)
                        .child(text(friend.name.clone()).font(k.ty.body_medium).color(k.c.text_base).truncate())
                        .children(line(field("pronouns"), k.c.text_faint))
                        .children(super::colour::rank_key(&friend).and_then(|key| {
                            line(i18n::display(key), slice::read(s, |sh| super::colour::name(sh, &friend, k)))
                        })),
                ),
        )
        .children(line(friend.status_text.clone(), k.c.text_base))
        .children(place_line(k, compact_place, stay, location))
        .children(super::badges::row_of(k, standing, &card.profile))
        .children(line(field("bio"), k.c.text_muted))
        .children(line(crate::ui::people::platform_name(&field("platform")), k.c.text_faint))
        .children(line(note, k.c.text_base))
        .children(line(
            if joined.is_empty() {
                joined
            } else {
                format!("{}: {joined}", i18n::display("dialog.user.info.date_joined"))
            },
            k.c.text_faint,
        ))
        .children((mutuals > 0).then(|| {
            let shown = card.mutuals.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
            let more = mutuals.saturating_sub(5);
            let extra = if more > 0 { format!(" +{more}") } else { String::new() };
            text(format!("{}: {shown}{extra}", i18n::display("dialog.user.mutual_friends.header")))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .wrap()
        }));
    let (id, key) = (hover.id.clone(), hover.key.clone());
    let surface = popover::raised(k, body, k.radius.lg)
        .on_hover_change(move |s: &mut State, over, _tx| change(s, &id, &key, over));
    layer.push(surface.anchored_fit(hover.key.clone(), Side::Left, Align::Start, 6.0));
}
