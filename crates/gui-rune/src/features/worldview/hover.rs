//! The card beside a world's name or picture while the pointer rests on it, for
//! any page: wrap the element in [`hover_card`].

use std::collections::BTreeMap;
use std::time::Duration;

use rune::{Align, El, Side, SurfaceFit, col, el, text};
use rune_kit::Kit;
use vrcx_0_runtime_host_desktop::local_data::WorldGetInput;

use super::model::{World, answer};
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;

const OPEN_DELAY: Duration = Duration::from_millis(500);
const CLOSE_DELAY: Duration = Duration::from_millis(120);
const WIDTH: f32 = 256.0;

#[derive(Debug, Clone, Default)]
pub struct Cards {
    /// The element the pointer is on, or was last on, and its world.
    anchor: Option<(String, String)>,
    /// What the card stands beside.
    beside: String,
    open: bool,
    seq: u64,
    /// `None` while asked for, or when VRChat would not say.
    worlds: BTreeMap<String, Option<World>>,
}

/// `trigger`, keyed `key` (unique on screen), showing the world's card on hover.
#[must_use]
pub fn hover_card(trigger: El, key: &str, world_id: &str) -> El {
    hover_card_beside(trigger, key, world_id, key)
}

/// [`hover_card`] for a name inside a card, keyed `beside`: next to all of it, so its
/// buttons and the people on it stay in reach.
#[must_use]
pub fn hover_card_beside(trigger: El, key: &str, world_id: &str, beside: &str) -> El {
    let trigger = trigger.key(key.to_owned());
    if !world_id.starts_with("wrld_") {
        return trigger;
    }
    let (key, world, beside) = (key.to_owned(), world_id.to_owned(), beside.to_owned());
    trigger.on_hover_change(move |s: &mut State, over, _| {
        change(s, &key, &world, over);
        if over {
            s.features.worldview.hover.beside.clone_from(&beside);
        }
    })
}

/// What the card was about has been opened: the card would only cover it.
pub fn dismiss(s: &mut State) {
    let cards = &mut s.features.worldview.hover;
    cards.seq += 1;
    cards.open = false;
    cards.anchor = None;
}

fn change(s: &mut State, key: &str, world: &str, over: bool) {
    crate::shell::hovered(s, Kind::World, world, over);
    if over && s.dialog.active.as_ref().is_some_and(|it| it.entity_id == world) {
        return;
    }
    let cards = &mut s.features.worldview.hover;
    let same = cards.anchor.as_ref().is_some_and(|(it, _)| it == key);
    if !over && !same {
        return;
    }
    cards.seq += 1;
    let seq = cards.seq;
    if over {
        cards.open &= same;
        cards.anchor = Some((key.to_owned(), world.to_owned()));
    }
    if over && cards.open {
        return;
    }
    let delay = if over { OPEN_DELAY } else { CLOSE_DELAY };
    s.backend.call_if(
        "worldview_hover",
        move |_host| async move {
            tokio::time::sleep(delay).await;
            Ok::<_, String>(())
        },
        move |s, _, _| {
            let cards = &mut s.features.worldview.hover;
            if cards.seq != seq {
                return false;
            }
            cards.open = over;
            if !over {
                cards.anchor = None;
            } else if let Some((_, world)) = cards.anchor.clone() {
                fetch(s, world);
            }
            true
        },
    );
}

fn fetch(s: &mut State, id: String) {
    if s.features.worldview.hover.worlds.get(&id).is_some_and(Option::is_some) {
        return;
    }
    s.features.worldview.hover.worlds.insert(id.clone(), None);
    let input = WorldGetInput { world_id: id.clone(), force: false, full: true };
    s.backend.call(
        "world_get",
        move |host| async move { host.local_data().world_get(input).await },
        move |s, result, _| {
            let world = result.and_then(|response| answer(response.status, &response.data));
            let world = world.ok().and_then(World::parse);
            s.features.worldview.hover.worlds.insert(id, world);
        },
    );
}

fn card(s: &State, k: &Kit, id: &str) -> El {
    let cards = &s.features.worldview.hover;
    let world = cards.worlds.get(id).and_then(Option::as_ref);
    let height = WIDTH * 9.0 / 16.0;
    let base = el().w(WIDTH).h(height).center().fill(k.c.surface_raised);
    let url = world.map(|w| if w.thumbnail_url.is_empty() { &w.image_url } else { &w.thumbnail_url });
    let picture = match url.and_then(|url| s.ui.images.get(&s.backend, url, WIDTH)) {
        Some(pixels) => base.child(el().w(WIDTH).h(height).pixels_fit(&pixels, SurfaceFit::Fill)),
        None => base.child(rune::icon(&crate::ui::icons::IMAGE, 24.0).color(k.c.icon_faint)),
    };
    let name = world.map(|w| w.name.clone()).filter(|name| !name.is_empty());
    let name = name.unwrap_or_else(|| i18n::display("dashboard.widget.unknown_world"));
    let mut words = col()
        .w_full()
        .gap(4.0)
        .padding(10.0)
        .child(text(name).font(k.ty.body_medium).color(k.c.text_base).w_full().truncate());
    if let Some(world) = world {
        if !world.author_name.is_empty() {
            words = words.child(text(world.author_name.clone()).font(k.ty.small).color(k.c.text_muted));
        }
        if world.says_more() {
            let text = text(crate::ui::plain_line(&world.description)).font(k.ty.small).color(k.c.text_muted);
            words = words.child(text.wrap_anywhere().max_lines(3).w_full());
        }
    }
    col().key("world-hover-card").w(WIDTH).clip_rounded(k.radius.lg).child(picture).child(words)
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let cards = &s.features.worldview.hover;
    let Some((key, id)) = cards.anchor.clone().filter(|_| cards.open) else {
        return;
    };
    let name = cards.worlds.get(&id).and_then(Option::as_ref).map(|w| w.name.clone()).unwrap_or_default();
    let (anchor, world) = (key, id.clone());
    let surface = crate::ui::floating(k, card(s, k, &id), k.radius.lg)
        .on_hover_change(move |s: &mut State, over, _| change(s, &anchor, &world, over))
        .on_press_tx(move |s: &mut State, tx| {
            s.features.worldview.hover.open = false;
            crate::shell::inspect(s, Kind::World, &id, &name, tx);
        });
    // A phone has no room beside a name, only under it.
    let side = if crate::ui::phone() { Side::Bottom } else { Side::Right };
    layer.push(surface.anchored_fit(cards.beside.clone(), side, Align::Start, 6.0));
}

#[cfg(test)]
pub fn sample(s: &mut State, key: &str, id: &str) {
    let cards = &mut s.features.worldview.hover;
    cards.anchor = Some((key.into(), id.into()));
    cards.beside = key.into();
    cards.open = true;
}
