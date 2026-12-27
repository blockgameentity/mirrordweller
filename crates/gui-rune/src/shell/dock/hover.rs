//! The card that appears beside a friend the pointer rests on.

use std::time::Duration;

use rune::{Align, El, Side, col, row, text};
use rune_kit::Kit;
use serde_json::{Value, json};

use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::location::parse_location;
use crate::shell::slice::{self, Hover, HoverProfile};
use crate::state::State;
use crate::store::Friend;

const OPEN_DELAY: Duration = Duration::from_millis(450);
/// Going down the list with a card open, it follows once the pointer slows.
const FOLLOW_DELAY: Duration = Duration::from_millis(110);
const CLOSE_DELAY: Duration = Duration::from_millis(220);

/// The pointer entered or left a friend's row.
pub fn change(s: &mut State, id: &str, key: &str, over: bool) {
    crate::shell::hovered(s, Entity::User, id, over);
    // Their profile is open beside it, and says all of this already.
    if over && s.dialog.active.as_ref().is_some_and(|it| it.entity_id == id) {
        return;
    }
    let wait = slice::edit_ui(s, |sh| {
        let seq = sh.hover_seq + 1;
        let delay = moved(&mut sh.hover, id, key, over, seq)?;
        sh.hover_seq = seq;
        delay.map(|delay| (seq, delay))
    });
    if let Some((seq, delay)) = wait {
        later(s, seq, over, delay);
    }
}

/// What a pointer entering or leaving `id` does to the card. `None` leaves everything
/// as it is; otherwise what waits so far is off, and the delay before the next step.
fn moved(hover: &mut Option<Hover>, id: &str, key: &str, over: bool, seq: u64) -> Option<Option<Duration>> {
    let Some(card) = hover.as_mut().filter(|card| card.open) else {
        if over {
            *hover = Some(Hover { id: id.to_owned(), key: key.to_owned(), next: None, seq, open: false });
            return Some(Some(OPEN_DELAY));
        }
        hover.take_if(|card| card.id == id)?;
        return Some(None);
    };
    let going = card.next.as_ref().map(|next| next.0.as_str());
    if over {
        let here = card.id == id;
        card.next = (!here).then(|| (id.to_owned(), key.to_owned()));
        card.seq = seq;
        return Some((!here).then_some(FOLLOW_DELAY));
    }
    // The row left behind has no say once the pointer is on another one.
    if going.is_some_and(|next| next != id) || (going.is_none() && card.id != id) {
        return None;
    }
    card.next = None;
    card.seq = seq;
    Some(Some(CLOSE_DELAY))
}

/// What the card was about has been opened: the card would only cover it.
pub fn dismiss(s: &mut State) {
    slice::edit_ui(s, |sh| {
        sh.hover_seq += 1;
        sh.hover = None;
    });
}

fn later(s: &mut State, seq: u64, open: bool, delay: Duration) {
    s.backend.call_if(
        "shell_hover",
        move |_host| async move {
            tokio::time::sleep(delay).await;
            Ok::<_, String>(())
        },
        move |s, _result, tx| {
            let id = slice::edit_ui(s, |sh| {
                let hover = sh.hover.as_mut().filter(|h| h.seq == seq)?;
                if !open {
                    sh.hover = None;
                    return Some(None);
                }
                if let Some((id, key)) = hover.next.take() {
                    (hover.id, hover.key) = (id, key);
                }
                hover.open = true;
                Some(Some(hover.id.clone()))
            });
            // The pointer asked for this, only a moment ago.
            if id.is_some() {
                tx.animated();
            }
            let changed = id.is_some();
            if let Some(id) = id.flatten() {
                load(s, &id);
            }
            changed
        },
    );
}

/// The profile, memo, moderation and mutual friends the card adds to the roster.
fn load(s: &mut State, id: &str) {
    if slice::read(s, |sh| sh.profiles.contains_key(id)) {
        return;
    }
    slice::edit_ui(s, |sh| sh.profiles.insert(id.to_owned(), HoverProfile::default()));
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
                slice::edit_ui(s, |sh| sh.profiles.remove(&key));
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
            slice::edit_ui(s, |sh| {
                const MAX_HOVER_PROFILES: usize = 128;
                if sh.profiles.len() >= MAX_HOVER_PROFILES {
                    let active = sh.hover.as_ref().map(|h| h.id.clone());
                    sh.profiles.retain(|k, _| active.as_deref() == Some(k.as_str()) || k == &key);
                }
                sh.profiles.insert(key, card);
            });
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
fn place_line(k: &Kit, place: String, region: &str, stay: Option<String>, location: String) -> Option<El> {
    if place.is_empty() {
        return None;
    }
    let words = match stay {
        Some(stay) => format!("{place} · {stay}"),
        None => place,
    };
    let line = text(words).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap_anywhere().grow(1.0).w(0.0);
    let line = row().w_full().gap(6.0).children(crate::ui::region_flag(k, region)).child(line);
    let world = parse_location(&location).world_id;
    if !world.starts_with("wrld_") {
        return Some(line);
    }
    Some(
        row()
            .key("hover-world")
            .role("button")
            .label(i18n::t("ui.dock.view_world", "View world"))
            .help(i18n::t("ui.dock.view_world", "View world"))
            .focusable(true)
            .w_full()
            .on_press_tx(move |s: &mut State, tx| {
                slice::edit_ui(s, |sh| sh.hover = None);
                crate::shell::inspect(s, Entity::World, &world, "", tx);
            })
            .child(line.w_full()),
    )
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some((hover, card, friend, (compact_place, region, location), since)) = slice::read(s, |sh| {
        let hover = sh.hover.clone().filter(|h| h.open)?;
        let card = sh.profiles.get(&hover.id).cloned().unwrap_or_default();
        let friend = person_of(s, &hover.id, &card.profile)?;
        let facts = super::facts::of(&friend, sh);
        let place = super::text::place(s, sh, &facts.location);
        let region = super::text::region(s, sh, &facts.location);
        let since = facts.since_ms;
        Some((hover.clone(), card, friend, (place, region, facts.location.clone()), since))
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
        (!value.is_empty()).then(|| text(value).font(crate::ui::small_print(k)).color(color).wrap_anywhere())
    };
    let joined = crate::i18n::moment::written_day(&field("date_joined"));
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
                    slice::edit_ui(s, |sh| sh.hover = None);
                    crate::shell::inspect(s, Entity::User, &id, &name, tx);
                })
                .children(super::looks::card_nameplate(s, &friend))
                .child(super::looks::card_avatar(s, k, &friend, 40.0))
                .child(
                    col()
                        .grow(1.0)
                        .w(0.0)
                        .gap(2.0)
                        .child(text(friend.name.clone()).font(k.ty.body_medium).color(k.c.text_base).truncate())
                        .children(line(field("pronouns"), k.c.text_faint))
                        .children(super::colour::rank_key(&friend).and_then(|key| {
                            line(i18n::display(key), slice::read(s, |sh| super::colour::name(sh, &friend, k)))
                        })),
                ),
        )
        .children(line(friend.status_text.clone(), k.c.text_base))
        .children(place_line(k, compact_place, &region, stay, location))
        .children(super::badges::row_of(k, standing, &card.profile))
        .children(line(field("bio"), k.c.text_muted))
        .children(line(crate::ui::people::platform_name(&field("platform")), k.c.text_faint))
        .children(line(note, k.c.text_base))
        .children(line(
            if joined.is_empty() {
                joined
            } else {
                i18n::labelled(i18n::display("dialog.user.info.date_joined"), &joined)
            },
            k.c.text_faint,
        ))
        .children((mutuals > 0).then(|| {
            let shown = card.mutuals.join(", ");
            text(i18n::labelled(i18n::display("dialog.user.mutual_friends.header"), &shown))
                .font(crate::ui::small_print(k))
                .color(k.c.text_muted)
                .wrap_anywhere()
        }));
    let (id, key) = (hover.id.clone(), hover.key.clone());
    let surface = crate::ui::floating(k, body, k.radius.lg)
        .on_hover_change(move |s: &mut State, over, _tx| change(s, &id, &key, over));
    let surface = crate::ui::motion::float(surface.key("hover-surface"));
    let side = if crate::ui::phone() { Side::Bottom } else { Side::Left };
    layer.push(surface.anchored_fit(hover.key.clone(), side, Align::Start, 6.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(id: &str) -> Option<Hover> {
        Some(Hover { id: id.to_owned(), key: id.to_owned(), next: None, seq: 1, open: true })
    }

    #[test]
    fn an_open_card_follows_the_pointer_whichever_row_reports_first() {
        for leave_first in [true, false] {
            let mut hover = open("a");
            if leave_first {
                assert_eq!(moved(&mut hover, "a", "a", false, 2), Some(Some(CLOSE_DELAY)));
            }
            assert_eq!(moved(&mut hover, "b", "b", true, 3), Some(Some(FOLLOW_DELAY)));
            if !leave_first {
                assert_eq!(moved(&mut hover, "a", "a", false, 4), None);
            }
            let card = hover.as_ref().expect("still open");
            assert!(card.open && card.seq == 3 && card.next.as_ref().is_some_and(|next| next.0 == "b"));
            // Off the list altogether: it closes.
            assert_eq!(moved(&mut hover, "b", "b", false, 5), Some(Some(CLOSE_DELAY)));
        }
    }

    #[test]
    fn a_row_only_passed_over_shows_nothing() {
        let mut hover = None;
        assert_eq!(moved(&mut hover, "a", "a", true, 1), Some(Some(OPEN_DELAY)));
        assert_eq!(moved(&mut hover, "a", "a", false, 2), Some(None));
        assert!(hover.is_none());
    }
}
