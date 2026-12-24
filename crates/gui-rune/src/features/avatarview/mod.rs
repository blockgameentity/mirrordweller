//! An avatar, in the dock or as a full page: what it looks like, who made it,
//! how heavy it is, and everything that can be done with it.

mod actions;
mod demo;
mod gallery;
mod gallery_view;
mod head;
mod info;
mod json;
mod load;
mod market;
mod menu;
mod model;
mod performance;
mod performance_view;
#[cfg(test)]
mod tests;
mod widgets;

use rune::{El, ScrollSpec, Tx, col, row as line};
use rune_kit::Kit;

use super::Feature;
use crate::backend::events::Event;
use crate::entitydialog::Kind;
use crate::features::avatars::{Row, Tag};
use crate::state::State;
use crate::store::Load;

pub use demo::{demo, demo_gallery, demo_json, demo_open, demo_performance, demo_wide};

/// Kept while another avatar is shown, so the choice carries over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Info,
    Performance,
    Gallery,
    Json,
}

/// What this feature remembers. Everything but the tab belongs to the avatar on
/// screen and goes with it.
#[derive(Debug, Clone, Default)]
pub struct Slice {
    pub id: String,
    /// Bumped per avatar shown, so late answers for another one are dropped.
    pub generation: u64,
    pub load: Load,
    pub avatar: Option<model::Avatar>,
    pub tab: Tab,
    pub local: load::Local,
    pub performance: performance::Stats,
    pub gallery: gallery::Gallery,
    /// A picture shown large.
    pub preview: Option<String>,
    /// When this was asked for, and the avatars shown before.
    pub read: Option<std::time::Instant>,
    pub kept: crate::store::Shelf<Slice>,
}

impl Slice {
    #[must_use]
    pub fn is(&self, generation: u64) -> bool {
        self.generation == generation
    }
}

pub static FEATURE: Feature = Feature {
    detail,
    overlays,
    inspected,
    on_event,
    ..Feature::named("avatarview")
};

/// The avatar `s.dialog` holds.
fn shown(s: &State) -> Option<&str> {
    s.dialog
        .active
        .as_ref()
        .filter(|it| it.kind == Kind::Avatar)
        .map(|it| it.entity_id.as_str())
}

/// The avatar `id` as the panel last read it, for the owner's dialogs.
#[must_use]
pub fn row(s: &State, id: &str) -> Option<Row> {
    let avatar = s.features.avatarview.avatar.as_ref()?;
    (avatar.row.id == id).then(|| avatar.row.clone())
}

/// VRChat answered a change with the avatar as it now is.
pub fn changed(s: &mut State, value: &serde_json::Value) {
    if let Some(avatar) = &mut s.features.avatarview.avatar {
        avatar.merge(value);
    }
}

/// My own tags for `id` were saved.
pub fn tagged(s: &mut State, id: &str, tags: &[Tag]) {
    if let Some(avatar) = &mut s.features.avatarview.avatar {
        if avatar.row.id == id {
            avatar.row.tags = tags.to_vec();
        }
    }
}

/// Asks VRChat again, after a change it does not answer with the avatar.
pub fn refresh(s: &mut State) {
    if s.features.avatarview.avatar.is_some() {
        load::fetch(s, true, false);
    }
}

/// The avatar is gone: close its panel.
pub fn deleted(s: &mut State, id: &str) {
    s.dialog.breadcrumbs.retain(|crumb| crumb.entity_id != id);
    if shown(s) == Some(id) {
        crate::shell::close_detail(s);
        s.features.avatarview = Slice {
            generation: s.features.avatarview.generation + 1,
            tab: s.features.avatarview.tab,
            ..Slice::default()
        };
    }
}

fn inspected(s: &mut State, _: &mut Tx) {
    if let Some(id) = shown(s).map(str::to_owned) {
        load::open(s, &id);
    }
}

fn on_event(s: &mut State, event: &Event, _: &mut Tx) {
    if event.name.contains("Moderation") && shown(s).is_some() {
        load::moderations(s);
    }
}

fn detail(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> Option<El> {
    let id = shown(s)?;
    let view = &s.features.avatarview;
    let body = col().key("avatar-view").w_full().h_full().min_h(0.0);
    let Some(avatar) = view.avatar.as_ref().filter(|_| view.id == id) else {
        let failed = view.id == id && matches!(view.load, Load::Failed(_));
        return Some(body.child(if failed { unavailable(k) } else { waiting(k) }));
    };
    let tabs = tabs(s);
    let tab = if tabs.iter().any(|(tab, _)| *tab == view.tab) {
        view.tab
    } else {
        Tab::Info
    };
    let content = match tab {
        Tab::Info => info::view(s, k, avatar),
        Tab::Performance => performance_view::view(s, k),
        Tab::Gallery => gallery_view::view(s, k, avatar),
        Tab::Json => json::view(k, avatar),
    };
    let chips = tabs.into_iter().map(|(next, label)| {
        let key = format!("avatar-tab-{next:?}");
        crate::ui::tab(k, &key, &label, tab == next, move |s, _| {
            s.features.avatarview.tab = next;
            if next == Tab::Gallery {
                gallery::ensure(s);
            }
        })
    });
    let pad = if wide { 20.0 } else { 12.0 };
    let page = col()
        .key(format!("avatar-{}", view.id))
        .w_full()
        .gap(12.0)
        .px(pad)
        .pb(16.0)
        .child(head::view(s, k, layer, avatar, wide))
        .child(line().key("avatar-tabs").w_full().flex_wrap().gap(2.0).children(chips))
        .child(crate::ui::motion::rise(col().key(format!("avatar-tab-body-{tab:?}")).w_full().child(content.w_full())));
    Some(body.scroll(ScrollSpec::default()).child(page))
}

fn tabs(s: &State) -> Vec<(Tab, String)> {
    let mut tabs = vec![(Tab::Info, "dialog.avatar.info.header")];
    if s.features.avatarview.performance.worth_showing() {
        tabs.push((Tab::Performance, "dialog.avatar.performance.header"));
    }
    tabs.push((Tab::Gallery, "dialog.avatar.info.gallery"));
    tabs.push((Tab::Json, "dialog.avatar.json.header"));
    tabs.into_iter()
        .map(|(tab, key)| (tab, crate::i18n::display(key)))
        .collect()
}

fn waiting(k: &Kit) -> El {
    col()
        .w_full()
        .h(240.0)
        .center()
        .gap(8.0)
        .px(20.0)
        .child(rune_kit::Spinner::new().build(k))
        .child(widgets::centered(
            k,
            &crate::i18n::display("dialog.avatar.loading.loading_avatar_profile"),
            k.c.text_base,
        ))
        .child(widgets::centered(
            k,
            &crate::i18n::display(
                "dialog.avatar.loading.fetching_the_current_vrchat_avatar_snapshot_for_this_dialog",
            ),
            k.c.text_muted,
        ))
}

fn unavailable(k: &Kit) -> El {
    let error = crate::i18n::display("dialog.avatar.description.avatar_snapshot_unavailable_description");
    let retry = widgets::small(
        k,
        "avatar-retry",
        crate::i18n::display("common.action.retry"),
        |s, _| load::reload(s),
    );
    col().w_full().h(280.0).child(crate::ui::empty(
        k,
        &crate::ui::icons::CIRCLE_ALERT,
        &crate::i18n::display("dialog.avatar.error.avatar_profile_unavailable"),
        &error,
        Some(retry),
    ))
}

fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if shown(s) == Some(s.features.avatarview.id.as_str()) {
        head::preview(s, k, layer);
    }
}
