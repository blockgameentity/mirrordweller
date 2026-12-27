//! The tabs of a person.

use rune::El;
use rune_kit::Kit;

use super::lists::{self, Tab};
use super::load::is_me;
use super::tabs::label;
use crate::i18n;
use crate::state::State;
use crate::ui::{TabItem, tab_line};

/// What the dock shows first: it has no room for all.
const DOCKED: [Tab; 4] = [Tab::Info, Tab::Mutual, Tab::Groups, Tab::Activity];

/// The line's name for `tab`. The dock is short of room: it says "Mutual", and
/// only the open tab carries its count.
fn name(s: &State, tab: Tab, open: Tab, wide: bool) -> String {
    let name = match tab {
        Tab::Mutual if !wide => i18n::t("ui.profile.mutual", "Mutual"),
        _ => label(tab),
    };
    match s.features.profile.lists.count(tab).filter(|_| wide || tab == open) {
        Some(count) => format!("{name} {count}"),
        None => name,
    }
}

pub(super) fn build(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let open = lists::current(s);
    let mut tabs = lists::offered(is_me(s), lists::opted_out(s));
    if !wide {
        // Stable, so the rest keep their order.
        tabs.sort_by_key(|tab| !DOCKED.contains(tab));
    }
    let tabs = tabs
        .into_iter()
        .map(|tab| TabItem { tab, key: format!("tab-{}", tab.key()), name: name(s, tab, open, wide) });
    tab_line(s, k, layer, "tabs", tabs.collect(), open, lists::choose)
}
