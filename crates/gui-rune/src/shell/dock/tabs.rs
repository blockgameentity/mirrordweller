//! The strip of tabs over the dock: friends, groups, favourite collections and
//! world rooms.

use rune::{El, col, icon, row, text};
use rune_kit::{Kit, Menu, MenuItem};

use super::facts;
use crate::i18n;
use crate::shell::slice::{self, Context, Target};
use crate::sidepanel::{SystemTab, TabItem};
use crate::state::State;
use crate::ui::icon_table;

/// The tab being shown.
#[must_use]
pub fn active(s: &State) -> String {
    let layout = &s.side_panel_layout;
    let groups = layout.iter().any(|it| it.id() == SystemTab::Groups.key() && it.visible());
    crate::sidepanel::active_tab(layout, &s.side_panel_tab, groups)
}

#[must_use]
pub fn label(item: &TabItem) -> String {
    match item {
        TabItem::System { key: SystemTab::Friends, .. } => i18n::display("side_panel.friends"),
        TabItem::System { key: SystemTab::Groups, .. } => i18n::display("side_panel.groups"),
        TabItem::FavoriteCollection { name, .. } | TabItem::WorldRooms { name, .. } => name.clone(),
    }
}

/// Normalises, shows and stores a new layout.
pub fn save_layout(s: &mut State, layout: &[TabItem]) {
    let json = crate::sidepanel::serialize_layout(layout);
    let value = serde_json::from_str(&json).unwrap_or_default();
    s.side_panel_layout = crate::sidepanel::normalize_layout(&value);
    crate::shell::config::set(s, crate::shell::config::TAB_LAYOUT, json);
}

/// Switches tabs and loads what the new one shows.
pub fn select(s: &mut State, id: &str) {
    s.side_panel_tab = id.to_owned();
    let world = s.side_panel_layout.iter().find_map(|item| match item {
        TabItem::WorldRooms { id: tab, world_id, .. } if tab == id => Some(world_id.clone()),
        _ => None,
    });
    if let Some(world) = world {
        super::rooms::refresh(s, &world, true);
    } else if id == SystemTab::Groups.key() {
        super::groups_data::refresh(s);
        super::groups_data::load_saved(s);
    }
}

/// The number a tab wears: people online, instances open.
fn count(s: &State, item: &TabItem) -> Option<usize> {
    match item {
        TabItem::System { key: SystemTab::Friends, .. } => s.store.roster.known().then(|| s.store.roster.online_count()),
        TabItem::System { key: SystemTab::Groups, .. } => {
            let open = slice::read(s, |sh| sh.group_instances.len());
            (open > 0).then_some(open)
        }
        TabItem::FavoriteCollection { source_group_keys, .. } => {
            let mut ids: Vec<String> = facts::favorite_sets(s)
                .into_iter()
                .filter(|set| source_group_keys.contains(&set.key))
                .flat_map(|set| set.ids)
                .collect();
            ids.sort_unstable();
            ids.dedup();
            let friends = &s.store.roster.friends;
            Some(ids.iter().filter(|id| friends.get(*id).is_some_and(|f| f.online())).count())
        }
        TabItem::WorldRooms { world_id, .. } => slice::read(s, |sh| {
            sh.rooms.contains_key(world_id).then(|| super::rooms::of(s, sh, world_id).len())
        }),
    }
}

/// The strip itself.
pub fn rail(s: &State, k: &Kit) -> El {
    let active = active(s);
    row()
        .key("dock-tabs")
        .role("tablist")
        .focus_group()
        .w_full()
        .px(8.0)
        .gap(2.0)
        .items_center()
        .children(crate::sidepanel::visible_tabs(&s.side_panel_layout).iter().map(|item| {
            let id = item.id().to_owned();
            let on = id == active;
            let name = label(item);
            let number = count(s, item);
            let spoken = number.map_or_else(|| name.clone(), |n| format!("{name}, {n}"));
            let (press, menu) = (id.clone(), id.clone());
            col()
                .key(format!("dock-tab-{id}"))
                .role("tab")
                .label(spoken.clone())
                .help(spoken)
                .checked(on)
                .focus_selected(on)
                .focusable(true)
                .h(30.0)
                .px(8.0)
                .justify_center()
                .radius(6.0)
                .hover_fill(k.c.hover)
                .on_press(move |s: &mut State| select(s, &press))
                .on_secondary_press(move |s: &mut State, at, _tx| {
                    let target = Target::Tab(menu.clone());
                    slice::edit(s, |sh| sh.context = Some(Context { target, at }));
                })
                .children(on.then(|| crate::ui::motion::chosen(k, "dock")))
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .child(
                            icon(icon_table::by_name(item.icon()), 14.0)
                                .color(if on { k.c.text_base } else { k.c.icon_muted }),
                        )
                        // Only the tab in front has room for its name.
                        .children(on.then(|| {
                            text(name).font(k.ty.small_medium).color(k.c.text_base).truncate()
                        }))
                        .children(number.map(|n| {
                            text(n.to_string()).font(k.ty.small).color(k.c.text_faint)
                        })),
                )
        }))
}

/// The right-click menu of one tab.
#[must_use]
pub fn menu(s: &State, mut menu: Menu, id: &str) -> Menu {
    let Some(item) = s.side_panel_layout.iter().find(|it| it.id() == id) else {
        return menu;
    };
    // The friends tab cannot be hidden.
    if id != SystemTab::Friends.key() {
        let hide = id.to_owned();
        menu = menu
            .item(
                MenuItem::new(i18n::display_with(
                    "side_panel.settings.custom_tabs.dynamic.hide_value",
                    &[("value", &label(item))],
                ))
                .icon(&crate::ui::icons::EYE_OFF)
                .on_select(move |s: &mut State| {
                    super::self_menu::close(s);
                    let mut layout = s.side_panel_layout.clone();
                    for item in layout.iter_mut().filter(|it| it.id() == hide) {
                        item.set_visible(false);
                    }
                    save_layout(s, &layout);
                }),
            )
            .separator();
    }
    menu.item(
        MenuItem::new(i18n::display("side_panel.settings.custom_tabs.configure"))
            .icon(&crate::ui::icons::SLIDERS_HORIZONTAL)
            .on_select(|s: &mut State| {
                super::self_menu::close(s);
                super::tab_dialog::open(s);
            }),
    )
}
