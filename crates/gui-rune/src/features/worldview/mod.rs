//! A world, in the dock or as a full page: who made it, what it is, the rooms
//! friends are in, and everything that can be done with it.

mod actions;
mod assets;
mod create;
mod create_model;
mod create_view;
pub use crate::features::gallery::crop;

mod demo;
mod edit;
mod edit_event;
mod edit_fields;
mod filters;
mod head;
mod history;
mod hover;

mod image;
mod info;
mod instance_actions;
mod instance_data;
mod instances;
mod instances_model;
mod json;
mod load;
mod menu;
mod model;
mod owner_model;
mod shots;
mod store;
#[cfg(test)]
mod tests;
mod widgets;

use rune::{El, ScrollSpec, Tx, col, row};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::entitydialog::Kind;
use crate::state::State;
use crate::store::Load;

/// Kept while another world is shown, so the choice carries over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Instances,
    Visits,
    Screenshots,
    Info,
    Store,
    Json,
}

/// What this feature remembers. Everything but the tab and when friends arrived
/// belongs to the world on screen and goes with it.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    /// What `s.dialog` holds: a world ID, or a location in one.
    pub entity: String,
    pub id: String,
    /// How often the end of the visits was reached.
    pub visits_more: usize,
    /// The room the world was opened from, empty when it was opened by ID.
    pub location: String,
    /// Bumped per world shown, so late answers for another one are dropped.
    pub generation: u64,
    pub load: Load,
    pub world: Option<model::World>,
    pub tab: Tab,
    pub personal: load::Personal,
    pub rooms: instance_data::Rooms,
    /// The new-instance dialog while it is open.
    pub create: Option<create_model::Form>,
    pub forms: edit::Forms,
    pub store: store::Store,
    pub shots: shots::Shots,
    /// The picture is shown large.
    pub preview: bool,
    pub domains_shown: bool,
    /// The element whose tooltip is shown.
    pub tip: Option<String>,
    /// The world hover card, wherever it was asked for.
    pub hover: hover::Cards,
    /// When this was asked for, and the worlds shown before, by entity.
    pub read: Option<std::time::Instant>,
    pub kept: crate::store::Shelf<Slice>,
}



impl Slice {
    #[must_use]
    pub fn is(&self, generation: u64) -> bool {
        self.generation == generation
    }
}

pub use create_model::Preset;
pub use demo::{demo, demo_open};

pub use hover::{dismiss as dismiss_hover, hover_card};
pub use load::ahead;



pub static FEATURE: Feature =
    Feature { detail, overlays, inspected, on_event, ..Feature::named("worldview") };

/// Shows the world and opens the new-instance form, for features elsewhere.
pub fn new_instance(s: &mut State, world_id: &str, name: &str, self_invite: bool, tx: &mut Tx) {
    new_instance_with(s, world_id, name, self_invite, Preset::default(), tx);
}

/// [`new_instance`] with a group, access type or region already chosen.
pub fn new_instance_with(s: &mut State, world_id: &str, name: &str, self_invite: bool, preset: Preset, tx: &mut Tx) {
    crate::shell::inspect(s, Kind::World, world_id, name, tx);
    load::open(s, world_id);
    create::open(s, self_invite, preset);
}


/// The entity of the world `s.dialog` holds.
fn shown(s: &State) -> Option<&str> {
    s.dialog.active.as_ref().filter(|it| it.kind == Kind::World).map(|it| it.entity_id.as_str())
}

fn inspected(s: &mut State, _: &mut Tx) {
    let Some(entity) = shown(s).map(str::to_owned) else {
        return;
    };
    load::open(s, &entity);
}

/// The world has arrived: read what hangs off it.
fn loaded(s: &mut State, force: bool) {
    if force {
        s.features.worldview.rooms.asked.clear();
    }
    assets::load(s);
    instance_data::load(s);
    enter(s);
}

/// Loads what the open tab needs.
fn enter(s: &mut State) {
    match s.features.worldview.tab {
        Tab::Store => store::ensure(s),
        Tab::Screenshots => shots::ensure(s),
        _ => {}
    }
}

fn on_event(s: &mut State, event: &Event, _: &mut Tx) {
    match event.name.as_str() {
        "realtimeFriendProjection" => {
            if let Some(list) = event.payload.get("locationTimeSnapshot").filter(|it| it.is_array()) {
                s.features.worldview.rooms.times = instance_data::times(list);
            }

            if shown(s).is_some() && s.features.worldview.load == Load::Ready {
                instance_data::details(s);
            }
        }
        "gameLogProjection" if shown(s).is_some() => instance_data::here(s),
        _ => {}
    }
}

fn detail(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> Option<El> {
    let entity = shown(s)?;
    let wv = &s.features.worldview;
    let body = col().key("world-view").w_full().h_full().min_h(0.0);
    let world = wv.world.as_ref().filter(|_| wv.entity == entity);
    let Some(world) = world else {
        let load = if wv.entity == entity { wv.load.clone() } else { Load::Loading };
        if let Load::Failed(error) = &load {
            return Some(body.child(failed(k, &wv.id, error)));
        }
        return Some(body.children(crate::ui::loading(k, &load, load::reload)));
    };
    let content = match wv.tab {
        Tab::Instances => instances::view(s, k, layer, world),
        Tab::Visits => history::view(s, k),
        Tab::Screenshots => shots::view(s, k),
        Tab::Info => info::view(s, k, world),
        Tab::Store => store::view(s, k),
        Tab::Json => json::view(k, world),
    };
    let tabs = menu::tabs(s).into_iter().map(|(tab, label)| {
        let key = format!("world-tab-{tab:?}");
        crate::ui::tab(k, &key, &label, wv.tab == tab, move |s, _| {
            s.features.worldview.tab = tab;
            enter(s);
        })
    });
    let pad = if wide { 20.0 } else { 12.0 };
    let page = col()
        .key(format!("world-{}", wv.id))
        .w_full()
        .gap(12.0)
        .px(pad)
        .pb(16.0)
        .child(head::view(s, k, layer, world, wide))
        .child(row().key("world-tabs").w_full().flex_wrap().gap(2.0).children(tabs))
        .child(crate::ui::motion::rise(col().key(format!("world-tab-body-{:?}", wv.tab)).w_full().child(content.w_full())));
    Some(body.scroll(ScrollSpec::default()).child(page))
}

fn failed(k: &Kit, id: &str, error: &str) -> El {
    let copied = id.to_owned();
    let buttons = row()
        .gap(6.0)
        .child(widgets::small(k, "retry", crate::i18n::display("common.action.retry"), load::reload))
        .child(widgets::small(k, "world-error-copy", crate::i18n::display("dialog.world.info.copy_id"), move |s, tx| {
            actions::copy(s, tx, &copied, "message.world.id_copied");
        }));
    crate::ui::empty(
        k,
        &crate::ui::icons::CIRCLE_ALERT,
        &crate::i18n::display("dialog.world.error.world_profile_unavailable"),
        error,
        Some(buttons),
    )
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    // These two belong to no one world: other pages open them.
    hover::overlay(s, k, layer);
    crop::overlay(s, k, layer);
    if shown(s)
 != Some(s.features.worldview.entity.as_str()) {
        return;
    }
    head::preview(s, k, layer);
    shots::overlay(s, k, layer);
    edit::overlay(s, k, layer);
    create_view::overlay(s, k, layer);
}
