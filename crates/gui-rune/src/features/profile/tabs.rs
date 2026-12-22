//! The tab strip and the controls every list shares.

use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Menu, MenuItem, Select, TextField};

use super::lists::{self, Tab};
use super::load::is_me;
use super::{tab_history, tab_info, tab_lists};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

pub(super) fn label(tab: Tab) -> String {
    match tab {
        Tab::Info => i18n::display("dialog.user.info.header"),
        Tab::Mutual => i18n::display("dialog.user.mutual_friends.header"),
        Tab::Groups => i18n::display("dialog.user.groups.header"),
        Tab::Worlds => i18n::display("dialog.user.worlds.header"),
        Tab::FavoriteWorlds => i18n::display("dialog.user.favorite_worlds.header"),
        Tab::Avatars => i18n::display("dialog.user.avatars.header"),
        Tab::Activity => i18n::display("dialog.user.activity.header"),
        Tab::Feed => i18n::t("ui.profile.shared_history", "Shared history"),
        Tab::Instances => i18n::display("dialog.previous_instances.header"),
        Tab::Json => i18n::display("dialog.user.json.header"),
    }
}

/// The tabs that stay in the dock's one line; the others are under "More".
const DOCKED: [Tab; 4] = [Tab::Info, Tab::Mutual, Tab::Groups, Tab::Activity];
const MORE: &str = "profile-tabs-more";

fn counted(s: &State, tab: Tab, name: String) -> String {
    match s.features.profile.lists.count(tab) {
        Some(count) => format!("{name} {count}"),
        None => name,
    }
}

/// A tab narrow enough for five to share the dock.
fn pill(
    k: &Kit,
    key: &str,
    name: String,
    on: bool,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let (fill, border, color) = if on {
        (k.c.surface_raised, k.c.border_strong, k.c.text_base)
    } else {
        (rune::Color::TRANSPARENT, k.c.border_muted, k.c.text_muted)
    };
    row()
        .key(key.to_owned())
        .role("button")
        .label(name.clone())
        .h(26.0)
        .px(7.0)
        .items_center()
        .radius(13.0)
        .fill(fill)
        .border(1.0, border)
        .hover_fill(k.c.hover)
        .on_press_tx(press)
        .child(text(name).font(k.ty.small_medium).color(color))
}

/// All of them on the wide page. In the dock only the open tab shows its count,
/// so that the line holds.
pub(super) fn strip(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    let open = lists::current(s);
    let offered = lists::offered(is_me(s), lists::opted_out(s));
    if wide {
        let tabs = offered.into_iter().map(|tab| {
            let name = counted(s, tab, label(tab));
            crate::ui::chip(k, &format!("tab-{}", tab.key()), &name, tab == open, move |s, tx| {
                lists::choose(s, tab, tx);
            })
        });
        return row().key("tabs").w_full().flex_wrap().gap(4.0).children(tabs);
    }
    let (docked, rest): (Vec<Tab>, Vec<Tab>) =
        offered.into_iter().partition(|tab| DOCKED.contains(tab));
    let pills = docked.into_iter().map(|tab| {
        let mut name = match tab {
            Tab::Mutual => i18n::t("ui.profile.mutual", "Mutual"),
            _ => label(tab),
        };
        if tab == open {
            name = counted(s, tab, name);
        }
        pill(k, &format!("tab-{}", tab.key()), name, tab == open, move |s, tx| {
            lists::choose(s, tab, tx);
        })
    });
    let hidden = rest.contains(&open);
    let trigger = pill(
        k,
        "tab-more",
        i18n::t("ui.profile.more", "More"),
        hidden,
        |s, _| s.ui.toggle(MORE),
    );
    let mut menu = Menu::new(MORE)
        .trigger(trigger)
        .open(s.ui.is_open(MORE))
        .on_close(|s: &mut State| s.ui.open = None);
    for tab in rest {
        let name = counted(s, tab, label(tab));
        menu = menu.item(MenuItem::new(name).checked(tab == open).on_select_tx(
            move |s: &mut State, tx| {
                s.ui.open = None;
                lists::choose(s, tab, tx);
            },
        ));
    }
    let line = row().w_full().gap(3.0).children(pills).child(menu.build(k, layer));
    let block = col().key("tabs").w_full().gap(8.0).child(line);
    // A tab from the menu is not named by the line above, so say which it is.
    block.children(hidden.then(|| {
        text(counted(s, open, label(open))).font(k.ty.ui_medium).color(k.c.text_base)
    }))
}

pub(super) fn body(s: &State, k: &Kit, layer: &mut Vec<El>, wide: bool) -> El {
    match lists::current(s) {
        Tab::Info => tab_info::build(s, k, wide),
        Tab::Mutual => tab_lists::mutual(s, k, layer),
        Tab::Groups => tab_lists::groups(s, k, layer),
        Tab::Worlds => tab_lists::worlds(s, k, layer, wide),
        Tab::FavoriteWorlds => tab_lists::favorite_worlds(s, k, wide),
        Tab::Avatars => tab_lists::avatars(s, k, layer, wide),
        Tab::Activity => super::activity_view::build(s, k, layer),
        Tab::Feed => tab_history::feed(s, k),
        Tab::Instances => tab_history::instances(s, k),
        Tab::Json => tab_history::json(s, k),
    }
}

/// A short note in place of content.
pub(super) fn note(k: &Kit, message: &str) -> El {
    text(message.to_owned()).font(k.ty.ui).color(k.c.text_muted).wrap().py(12.0).w_full()
}

/// What stands in for rows that are not here, or `None` once they are.
pub(super) fn waiting(
    k: &Kit,
    load: &Load,
    have_rows: bool,
    retry: impl Fn(&mut State, &mut Tx) + 'static,
) -> Option<El> {
    match load {
        Load::Ready => None,
        Load::Idle | Load::Loading if have_rows => None,
        Load::Idle | Load::Loading => Some(
            row()
                .key("tab-loading")
                .w_full()
                .py(20.0)
                .justify_center()
                .child(rune_kit::Spinner::new().build(k)),
        ),
        Load::Failed(error) => Some(
            col().key("tab-error").w_full().gap(8.0).items_start().child(note(k, error)).child(
                Button::new(i18n::t("ui.profile.retry", "Try again"))
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press_tx(retry)
                    .build(k)
                    .key("tab-retry"),
            ),
        ),
    }
}

/// A drop-down of `(value, label)` pairs.
pub(super) fn select(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    current: &str,
    options: Vec<(&'static str, String)>,
    pick: impl Fn(&mut State, &'static str, &mut Tx) + Clone + 'static,
) -> El {
    let labels: Vec<String> = options.iter().map(|(_, label)| label.clone()).collect();
    let chosen = options.iter().find(|(value, _)| *value == current).map(|(_, label)| label.as_str());
    let values = options.clone();
    Select::new(key, &labels)
        .width(150.0)
        .current(chosen)
        .open(s.ui.is_open(key))
        .on_toggle(move |s: &mut State| s.ui.toggle(key))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, label, tx| {
            s.ui.open = None;
            if let Some((value, _)) = values.iter().find(|(_, known)| known == label) {
                pick(s, value, tx);
            }
        })
        .build(k, layer)
}

/// The search box of the list on `tab`.
pub(super) fn search(s: &State, k: &Kit, tab: Tab, placeholder: &str) -> El {
    let edit = s.features.profile.lists.search.get(&tab).cloned().unwrap_or_default();
    TextField::new(placeholder.to_owned(), &edit)
        .placeholder(placeholder.to_owned())
        .hide_label()
        .on_edit(move |s: &mut State| s.features.profile.lists.search.entry(tab).or_default())
        .build(k)
        .key(format!("search-{}", tab.key()))
        .w_full()
}

/// "Show more" below a list that was cut off.
pub(super) fn more(k: &Kit, tab: Tab, total: usize, shown: usize) -> Option<El> {
    (total > shown).then(|| {
        let left = total - shown;
        Button::new(format!("{} ({left})", i18n::t("ui.profile.show_more", "Show more")))
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(move |s: &mut State| s.features.profile.lists.more(tab))
            .build(k)
            .key("show-more")
    })
}

/// A small icon button that asks for a tab again.
pub(super) fn refresh(k: &Kit, tab: Tab) -> El {
    rune_kit::IconButton::new(&icons::REFRESH_CW)
        .label(i18n::display("common.actions.refresh"))
        .help(i18n::display("common.actions.refresh"))
        .on_press_tx(move |s: &mut State, tx| super::fetch::fetch(s, tab, tx))
        .build(k)
        .key(format!("refresh-{}", tab.key()))
}
