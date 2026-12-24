//! Under the sections: pinned pages, dashboards and group instances.

use rune::{El, col, el, row, text};
use rune_kit::Kit;

use super::layout::{DASHBOARD_PREFIX, Leaf, Node};
use super::{Entry, activate, entry, folder_title, glyph, open_menu, title, unseen, visible};
use super::GROUP_CARDS;
use crate::shell::{config, slice};
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::icons;

pub(super) fn pinned(s: &State, k: &Kit, slim: bool, hints: bool) -> Vec<El> {
    let nav_state = super::current_rc(s);
    let (layout, boards) = &*nav_state;
    let mut position = 0;
    let mut out = Vec::new();
    let pin = |leaf: &Leaf, indent: bool, position: &mut usize| {
        *position += 1;
        let key = leaf.key.clone();
        let label = title(&key, &boards);
        let on = match key.strip_prefix(DASHBOARD_PREFIX) {
            Some(id) => s.route == Route::Dashboard && slice::read(s, |sh| sh.dashboard == id),
            None => crate::nav::definition(&key).and_then(|d| d.route) == Some(s.route),
        };
        let (press, menu) = (key.clone(), key.clone());
        entry(
            k,
            Entry {
                key: format!("pin-{key}"),
                glyph: glyph(leaf, &boards),
                label: &label,
                on,
                slim,
                dot: unseen(s, &key),
                hint: (hints && *position <= 9).then_some(*position),
                indent,
            },
        )
        .on_press_tx(move |s: &mut State, tx| activate(s, &press, tx))
        .on_secondary_press(move |s: &mut State, at, _tx| open_menu(s, &menu, at))
    };
    for node in &layout.nodes {
        match node {
            Node::Item(leaf) if visible(s, &leaf.key) => out.push(pin(leaf, false, &mut position)),
            Node::Item(_) => {}
            Node::Folder { id, name, name_key, icon: stored, items } => {
                let shown: Vec<&Leaf> =
                    items.iter().filter(|leaf| visible(s, &leaf.key)).collect();
                if shown.is_empty() {
                    continue;
                }
                let open = slice::read(s, |sh| sh.nav_open.contains(id));
                let label = folder_title(name, name_key);
                let toggle = id.clone();
                let menu = id.clone();
                let folder = Leaf { key: String::new(), icon: stored.clone() };
                let picture = if folder.icon.is_empty() {
                    &icons::FOLDER
                } else {
                    glyph(&folder, &boards)
                };
                out.push(
                    entry(
                        k,
                        Entry {
                            key: format!("folder-{id}"),
                            glyph: picture,
                            label: &label,
                            on: false,
                            slim,
                            dot: !open && shown.iter().any(|leaf| unseen(s, &leaf.key)),
                            hint: None,
                            indent: false,
                        },
                    )
                    .expanded(open)
                    .children((!slim).then(|| {
                        crate::ui::motion::chevron(open, 12.0, k.c.icon_faint)
                    }))
                    .on_press(move |s: &mut State| {
                        slice::edit(s, |sh| {
                            if !sh.nav_open.remove(&toggle) {
                                sh.nav_open.insert(toggle.clone());
                            }
                        });
                    })
                    .on_secondary_press(move |s: &mut State, at, _tx| open_menu(s, &menu, at)),
                );
                if open {
                    out.extend(shown.into_iter().map(|leaf| pin(leaf, true, &mut position)));
                } else {
                    position += shown.len();
                }
            }
        }
    }
    out
}

/// Whether open group instances are already visible elsewhere on screen.
fn group_instances_already_shown(s: &State) -> bool {
    if matches!(s.visible_route(), Route::MyGroups | Route::FavoriteGroups) {
        return true;
    }
    if s.visible_route() == Route::FriendLocations
        && !s.features.now.prefs.worlds_view
        && s.features.now.places.segment == crate::features::now::places::model::Segment::Groups
    {
        return true;
    }
    if crate::shell::panel::visible(s)
        && !crate::shell::full_page(s)
        && (!s.dialog.is_open() || crate::shell::dock::both(s))
        && matches!(
            s.side_panel_layout
                .iter()
                .find(|item| item.id() == crate::shell::dock::tabs::active(s)),
            Some(crate::sidepanel::TabItem::System {
                key: crate::sidepanel::SystemTab::Groups,
                ..
            })
        )
    {
        return true;
    }
    false
}

/// Open instances of the user's groups, when that setting is on and group
/// instances are not already displayed in the main pane or dock.
pub(super) fn group_cards(s: &State, k: &Kit) -> Option<El> {
    if group_instances_already_shown(s) {
        return None;
    }
    let cards: Vec<(String, String, String, String)> = slice::read(s, |sh| {
        if !config::flag(sh, "sidebarShowGroupInstances", false) {
            return Vec::new();
        }
        crate::shell::dock::groups_data::cards(s, sh, GROUP_CARDS)
    });
    if cards.is_empty() {
        return None;
    }
    Some(
        col()
            .key("nav-groups")
            .w_full()
            .gap(2.0)
            .pt(8.0)
            .child(
                text(i18n::display("side_panel.group_instances"))
                    .font(k.ty.small_medium)
                    .color(k.c.text_faint)
                    .px(10.0),
            )
            .children(cards.into_iter().enumerate().map(|(i, (id, name, world, image))| {
                let face = match s.ui.images.get(&s.backend, &image, 24.0) {
                    Some(pixels) => el()
                        .size(24.0, 24.0)
                        .radius(6.0)
                        .pixels_fit(&pixels, rune::SurfaceFit::Fill),
                    None => el().size(24.0, 24.0).radius(6.0).fill(k.c.surface_raised),
                };
                let title = name.clone();
                row()
                    .key(format!("nav-group-{i}"))
                    .role("button")
                    .label(format!("{world}, {name}"))
                    .help(world.clone())
                    .w_full()
                    .h(40.0)
                    
                    .px(6.0)
                    .gap(8.0)
                    .items_center()
                    .radius(8.0)
                    .hover_fill(k.c.hover)
                    .on_press_tx(move |s: &mut State, tx| {
                        crate::shell::inspect(s, crate::entitydialog::Kind::Group, &id, &title, tx);
                    })
                    .child(face)
                    .child(
                        col()
                            .grow(1.0)
                            .w(0.0)
                            .child(text(world).font(k.ty.small_medium).color(k.c.text_base).truncate())
                            .child(text(name).font(k.ty.small).color(k.c.text_muted).truncate()),
                    )
            })),
    )
}
