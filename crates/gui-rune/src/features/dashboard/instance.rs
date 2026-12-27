//! The current-instance widget: where I am and who is there.

use chrono::{Local, TimeZone};
use rune::{El, col, el, icon, row, spacer, text};
use rune_kit::Kit;
use serde_json::Value;
use vrcx_0_core::trust::compute_trust_level;

use super::data::{Player, Room};
use super::{Address, lists};
use crate::dashboard::known_instance_columns;
use crate::i18n;
use crate::state::State;
use crate::store::Friend;
use crate::ui::{self, Affinity, icons};

pub use crate::i18n::duration::text as elapsed;

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn summary(k: &Kit, room: &Room) -> El {
    let parsed = crate::location::parse_location(&room.location);
    let world = if room.world_name.is_empty() {
        i18n::display("dashboard.widget.unknown_world")
    } else {
        room.world_name.clone()
    };
    let count = if room.count > 0 { room.count } else { room.players.len() as i64 };
    let created = crate::iso::parse_millis(&room.created_at)
        .and_then(|at| Local.timestamp_millis_opt(at).single())
        .map_or_else(String::new, |t| {
            crate::features::sessions::time::short(t.timestamp_millis())
        });
    let facts = [
        i18n::plural("ui.sessions.players_count", usize::try_from(count).unwrap_or(0)),
        if parsed.instance_name.is_empty() { String::new() } else { format!("#{}", parsed.instance_name) },
        crate::accesstype::name(&parsed.access_type_name),
        room.group_name.clone(),
        created,
    ];
    let line: Vec<String> = facts.into_iter().filter(|f| !f.is_empty()).collect();
    let (id, title) = (parsed.world_id.clone(), world.clone());
    let link = row()
        .key("instance-world")
        .role("link")
        .label(world.clone())
        .radius(4.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, crate::entitydialog::Kind::World, &id, &title, tx);
        })
        .child(text(world.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate().help(world.clone()));
    let named = super::place::Place { location: room.location.clone(), world_name: world };
    let name = super::place::menu_on(link, named);
    col()
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(2.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(row().w_full().child(name))
        .child(
            row()
                .w_full()
                .gap(5.0)
                .items_center()
                .children(crate::ui::location_flag(k, &room.location))
                .child(text(line.join(" · ")).font(k.ty.small).color(k.c.text_muted).truncate().shrink().help(line.join(" · "))),
        )
}

fn marks(s: &State, k: &Kit, player: &Player) -> El {
    row().w(16.0).items_center().child(match Affinity::of(s, &player.user_id) {
        Some(affinity) => affinity.mark(k, 12.0),
        None => icon(&icons::USER, 12.0).color(k.c.icon_faint),
    })
}

/// A friend's rank, in the colour the user gave that rank.
fn rank(s: &State, k: &Kit, friend: Option<&Friend>) -> El {
    let Some(friend) = friend else { return el().w(96.0) };
    let tags: Vec<String> = friend
        .extra
        .get("tags")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|tag| tag.as_str().map(str::to_owned))
        .collect();
    let developer = friend.extra.get("developerType").and_then(Value::as_str).unwrap_or_default();
    let level = compute_trust_level(&tags, developer);
    let user = serde_json::json!({ "$trustClass": level.trust_class() });
    let chosen = crate::trust::trust_color_for(Some(&user), s.features.dashboard.prefs.trust_colors.as_ref());
    let color = ui::contrast::hex_on_page(&chosen, k).unwrap_or(k.c.text_muted);
    let label = crate::trust::rank_name(level.trust_level());
    text(label.clone()).font(k.ty.small).color(color).w(96.0).truncate().help(label)
}

fn platform(k: &Kit, name: &str, narrow: bool) -> El {
    let (label, glyph) = match name.to_ascii_lowercase().as_str() {
        "standalonewindows" | "pc" | "windows" => ("PC".to_owned(), Some(&icons::MONITOR)),
        "android" | "quest" => ("Android".to_owned(), Some(&icons::SMARTPHONE)),
        "ios" => ("iOS".to_owned(), Some(&icons::SMARTPHONE)),
        other => (other.to_owned(), None),
    };
    row()
        .w(if narrow { 16.0 } else { 70.0 })
        .gap(4.0)
        .items_center()
        .help(label.clone())
        .children(glyph.map(|g| icon(g, 12.0).color(k.c.icon_muted)))
        .children((!narrow).then(|| text(label).font(k.ty.small).color(k.c.text_muted)))
}

/// Below this width a player's rank is left out and the platform is only its picture.
const NARROW: f32 = 420.0;

fn player(s: &State, k: &Kit, player: &Player, columns: &[String], key: &str, now: i64, narrow: bool) -> El {
    let has = |column: &str| columns.iter().any(|c| c == column) && !(narrow && column == "rank");
    let friend = s.store.roster.friends.get(&player.user_id);
    let name = if player.name.is_empty() {
        friend.map_or("", |f| f.name.as_str())
    } else {
        &player.name
    };
    let mut out = row().key(key.to_owned()).w_full().h(26.0).gap(8.0).items_center();
    if has("icon") {
        out = out.child(marks(s, k, player));
    }
    out = out.child(lists::person(s, k, key, &player.user_id, name)).child(spacer());
    if has("rank") {
        out = out.child(rank(s, k, friend));
    }
    if has("status") {
        let status = friend.map(|f| f.status.clone()).filter(|status| !status.is_empty());
        out = out.child(row().w(10.0).children(status.map(|status| {
            el().size(9.0, 9.0)
                .radius(4.5)
                .fill(ui::kit::status_color(&status))
                .help(ui::status_name(&status))
        })));
    }
    if has("timer") {
        let words = if player.joined_ms > 0 { elapsed(now - player.joined_ms) } else { String::new() };
        out = out.child(text(words).font(k.ty.small).color(k.c.text_muted).w(52.0));
    }
    if has("platform") {
        out = out.child(platform(k, friend.map_or("", |f| f.platform.as_str()), narrow));
    }
    if has("language") {
        let record = friend.map(|f| Value::Object((*f.extra).clone()));
        let languages = crate::trust::profile_language_rows(record.as_ref());
        let shown = &languages[..languages.len().min(2)];
        out = out.child(crate::ui::language_flags(k, shown.iter().map(|(code, _)| code)).w(56.0));
    }
    out
}

pub fn rows(s: &State, k: &Kit, room: &Room, config: &Value, address: Address) -> El {
    let columns = known_instance_columns(Some(config));
    let now = now_ms();
    let prefix = super::widget::prefix(address);
    let narrow = super::panel_width(s, address) < NARROW;
    let players = room
        .players
        .iter()
        .enumerate()
        .map(|(at, p)| player(s, k, p, &columns, &format!("{prefix}-{at}"), now, narrow));
    col().child(summary(k, room)).child(col().w_full().px(10.0).py(4.0).children(players))
}
