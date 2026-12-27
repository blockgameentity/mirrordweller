//! The tabs of a group.

use rune::{El, Tx, col};
use rune_kit::Kit;

use super::{Tab, instances_model, load};
use crate::i18n;
use crate::state::State;
use crate::ui::{TabItem, tab_line};

/// A tab of `None` opens the visit history.
fn items(s: &State) -> Vec<TabItem<Option<Tab>>> {
    let rooms = instances_model::of_group(s).len();
    let display = i18n::display;
    let all = [
        (Some(Tab::Info), "info", display("dialog.group.overview.header")),
        (Some(Tab::Instances), "instances", i18n::display("dialog.group.info.instances")),
        (Some(Tab::Events), "events", i18n::display("dialog.group.events.header")),
        (Some(Tab::Posts), "posts", display("dialog.group.posts.header")),
        (Some(Tab::Members), "members", display("dialog.group.members.header")),
        (Some(Tab::Gallery), "gallery", i18n::display("dialog.group.gallery.header")),
        (Some(Tab::Store), "store", display("economy.store_header")),
        (None, "history", display("dialog.previous_instances.header")),
        (Some(Tab::Json), "json", display("dialog.group.json.header")),
    ];
    all.into_iter()
        .filter(|(tab, ..)| tab.is_none_or(|tab| load::has_tab(s, tab)))
        .map(|(tab, key, name)| {
            let name = if tab == Some(Tab::Instances) { format!("{name} {rooms}") } else { name };
            TabItem { tab, key: format!("group-tab-{key}"), name }
        })
        .collect()
}

fn choose(s: &mut State, tab: Option<Tab>, tx: &mut Tx) {
    match tab {
        Some(tab) => load::show(s, tab, tx),
        None => {
            let id = s.features.groupview.id.clone();
            let name = super::model::str_of(&s.features.groupview.profile, "name").to_owned();
            crate::features::invites::previous_instances(s, crate::entitydialog::Kind::Group, &id, &name, tx);
        }
    }
}

pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>, pad: f32) -> El {
    let open = Some(s.features.groupview.tab);
    let line = tab_line(s, k, layer, "group-tabs", items(s), open, choose);
    col().w_full().px(pad).pb(10.0).child(line)
}
