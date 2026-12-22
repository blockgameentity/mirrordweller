//! The instance above the table: the world, who made it, how full and how long.

use rune::{El, SurfaceFit, col, el, icon, row, text};
use rune_kit::{Dialog, Kit};

use super::model::elapsed;
use super::rows;
use crate::entitydialog::Kind;
use crate::features::now::{info, labels, parts};
use crate::i18n::display;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::icons;

/// A line of text that opens something.
fn link(k: &Kit, key: &str, label: String, kind: Kind, id: String) -> El {
    let name = label.clone();
    text(label)
        .key(key.to_owned())
        .font(k.ty.small_medium)
        .color(k.c.text_base)
        .truncate()
        .focusable(true)
        .label(name.clone())
        .on_press_tx(move |s: &mut State, tx| parts::inspect(s, kind, &id, &name, tx))
}

fn quiet(k: &Kit, value: String) -> El {
    text(value).font(k.ty.small).color(k.c.text_muted)
}

fn home_world(s: &State) -> String {
    let home = s
        .store
        .session
        .as_ref()
        .and_then(|session| session.user.get("homeLocation"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let parsed = parse_location(home).world_id;
    if parsed.is_empty() { home.to_owned() } else { parsed }
}

/// `None` while there is no world to talk about.
pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, player_count: usize, now_ms: i64) -> Option<El> {
    let players = &s.features.now.players;
    let location = players.location.as_str();
    let parsed = parse_location(location);
    let world_id = if parsed.world_id.is_empty() { &players.context.world_id } else { &parsed.world_id };
    if !s.features.now.live.game_running || world_id.is_empty() {
        return None;
    }
    let world = s.features.now.info.world(world_id);
    let name = world
        .map(|world| world.name.clone())
        .filter(|name| !name.is_empty())
        .or_else(|| Some(players.context.world_name.clone()).filter(|name| !name.is_empty()))
        .unwrap_or_else(|| info::world_name(s, location, None));
    let thumbnail = world.map_or("", |w| if w.thumbnail.is_empty() { &w.image } else { &w.thumbnail });
    let full_image = world.map_or_else(String::new, |w| {
        if w.image.is_empty() { w.thumbnail.clone() } else { w.image.clone() }
    });
    let picture = parts::picture(s, k, thumbnail, 96.0, 72.0).key("players-world-picture");
    let picture = if full_image.is_empty() {
        picture
    } else {
        picture.focusable(true).label(name.clone()).on_press(move |s: &mut State| {
            s.features.now.players.preview = Some(full_image.clone());
        })
    };

    let mut title = row().gap(6.0).items_center().w_full();
    if home_world(s) == *world_id {
        title = title.child(icon(&icons::HOUSE, 14.0).color(k.c.icon_muted));
    }
    let target = if parsed.is_real_instance && !location.is_empty() { location } else { world_id };
    title = title.child(link(k, "players-world", name.clone(), Kind::World, target.to_owned()));
    if let Some(world) = world {
        if !world.author_name.is_empty() {
            let author = link(k, "players-author", world.author_name.clone(), Kind::User, world.author_id.clone());
            title = title.child(quiet(k, "\u{b7}".into())).child(author);
        }
        let status = if world.labs {
            Some("dialog.world.tags.labs")
        } else {
            match world.release_status.as_str() {
                "public" => Some("dialog.world.tags.public"),
                "private" => Some("dialog.world.tags.private"),
                _ => None,
            }
        };
        if let Some(key) = status {
            title = title.child(quiet(k, format!("\u{b7} {}", display(key))));
        }
        if world.avatar_scaling_disabled {
            title = title.child(quiet(k, format!("\u{b7} {}", display("dialog.world.tags.avatar_scaling_disabled"))));
        }
    }

    let mut instance = row().gap(8.0).items_center().w_full();
    instance = instance.child(quiet(k, labels::access(location)));
    let region = labels::region(location);
    if !region.is_empty() {
        instance = instance.child(quiet(k, region));
    }
    if let Some(group) = labels::group(s, location) {
        let id = parsed.group_id.clone().unwrap_or_default();
        instance = instance.child(link(k, "players-group-name", group, Kind::Group, id));
    } else if !players.context.group_name.is_empty() {
        instance = instance.child(quiet(k, players.context.group_name.clone()));
    }
    if labels::age_gated(location) {
        instance = instance.child(text("18+").font(k.ty.small_medium).color(k.c.warning.fg));
    }

    let mut middle = col().grow(1.0).w(0.0).gap(4.0).child(title).child(instance);
    if let Some(description) = world.map(|w| w.description.as_str()).filter(|d| !d.is_empty() && *d != name) {
        let body = quiet(k, description.to_owned()).key("players-description").w_full();
        let body = if players.description_open { body.wrap() } else { body.truncate() };
        middle = middle.child(body.focusable(true).label(description.to_owned()).on_press(|s: &mut State| {
            s.features.now.players.description_open = !s.features.now.players.description_open;
        }));
    }

    let capacity = labels::population(s, location)
        .1
        .or_else(|| world.map(|w| w.capacity).filter(|c| *c > 0));
    let mut facts = row().gap(12.0).items_center();
    if player_count > 0 {
        let count = i64::try_from(player_count).unwrap_or(i64::MAX);
        let color = if capacity.is_some_and(|c| count >= c) { k.c.warning.fg } else { k.c.text_base };
        facts = facts.child(
            row()
                .gap(4.0)
                .items_center()
                .key("players-count")
                .help(display("dialog.world.info.capacity"))
                .child(icon(&icons::USERS_ROUND, 14.0).color(k.c.icon_muted))
                .child(text(labels::count_text(Some(count), capacity)).font(k.ty.ui).color(color)),
        );
    }
    let started = rows::started_ms(s);
    if started > 0 && now_ms > started {
        facts = facts.child(
            row()
                .gap(4.0)
                .items_center()
                .key("players-elapsed")
                .help(display("table.playerList.timer"))
                .child(icon(&icons::CLOCK, 14.0).color(k.c.icon_muted))
                .child(quiet(k, elapsed(now_ms - started))),
        );
    }

    if let Some(url) = &players.preview {
        let pixels = s.ui.images.get(&s.backend, url, 640.0);
        let image = match pixels {
            Some(pixels) => el().w_full().h(360.0).radius(8.0).pixels_fit(&pixels, SurfaceFit::Fit),
            None => el().w_full().h(360.0).center().child(rune_kit::Spinner::new().build(k)),
        };
        Dialog::new("players-preview", name)
            .open(true)
            .width(680.0)
            .fit()
            .child(image)
            .on_close(|s: &mut State| s.features.now.players.preview = None)
            .build(k, layer);
    }

    Some(
        row()
            .key("players-header")
            .w_full()
            .px(20.0)
            .pb(12.0)
            .gap(12.0)
            .items_start()
            .child(picture)
            .child(middle)
            .child(facts),
    )
}
