//! The Groups tab: saved collections first, then every other group with an
//! open instance.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

use rune::{El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::{IconButton, IconButtonVariant, Kit};

use super::open_instance::OpenInstance;
use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice::{self, Context, Shell, Target};
use crate::state::State;
use crate::ui::{self, icons};

/// Instances of one group shown before the rest is folded away.
const FIRST: usize = 5;
/// How large a row draws its world.
const PICTURE: (f32, f32) = (44.0, 32.0);

#[derive(Debug, Clone)]
enum Row {
    Section { key: &'static str, title: String },
    Collection { id: String, name: String, count: usize },
    Header { key: String, group: String, name: String, count: usize, open: bool },
    Instance { key: String, instance: Rc<OpenInstance> },
    /// Shows or folds the rest of a group with many instances.
    More { key: String, group: String, total: usize, open: bool },
    Message(String),
}

impl Row {
    fn key(&self) -> String {
        match self {
            Self::Section { key, .. } => format!("section-{key}"),
            Self::Collection { id, .. } => format!("collection-{id}"),
            Self::Header { key, .. } | Self::Instance { key, .. } | Self::More { key, .. } => key.clone(),
            Self::Message(_) => "message".to_owned(),
        }
    }
}

/// The open instances the user's settings let through.
pub(super) fn visible(sh: &Shell) -> impl Iterator<Item = &Rc<OpenInstance>> {
    let (gated, hide_empty) = (sh.prefs.show_age_gated, sh.prefs.hide_empty_instances);
    sh.group_instances
        .iter()
        .filter(|it| !it.closed)
        .filter(move |it| gated || !it.age_gated)
        .filter(move |it| !hide_empty || it.users.is_some_and(|n| n > 0))
}

/// What the group is called: as the user's own list has it, or as the instance says.
pub(super) fn name_of(sh: &Shell, group: &str, instance: Option<&Rc<OpenInstance>>) -> String {
    let known = sh.group_names.get(group).map(String::as_str);
    known
        .or_else(|| instance.map(|it| it.group_name.as_str()).filter(|name| !name.is_empty()))
        .unwrap_or(group)
        .to_owned()
}

type Group<'a> = (String, Vec<&'a Rc<OpenInstance>>);

/// Groups in the user's own order, then the rest by name; in each, the liveliest
/// instance that still has room first.
fn by_group(sh: &Shell) -> Vec<Group<'_>> {
    let mut found: BTreeMap<&str, Vec<&Rc<OpenInstance>>> = BTreeMap::new();
    for instance in visible(sh) {
        found.entry(&instance.group).or_default().push(instance);
    }
    let mut groups: Vec<Group<'_>> = found.into_iter().map(|(id, rows)| (id.to_owned(), rows)).collect();
    for (_, rows) in &mut groups {
        rows.sort_by_key(|it| (it.full(), Reverse(it.users)));
    }
    groups.sort_by_cached_key(|(id, rows)| {
        let place = sh.group_order.iter().position(|it| it == id).unwrap_or(usize::MAX);
        let name = rows.first().map_or(id, |it| &it.group_name).to_lowercase();
        (place, name, id.clone())
    });
    groups
}

struct Source<'a> {
    sh: &'a Shell,
    collapsed: &'a BTreeSet<String>,
    query: &'a str,
}

impl Source<'_> {
    fn matches(&self, name: &str) -> bool {
        self.query.is_empty() || name.to_lowercase().contains(self.query)
    }

    fn name_of(&self, id: &str, rows: &[&Rc<OpenInstance>]) -> String {
        name_of(self.sh, id, rows.first().copied())
    }

    fn push_group(
        &self,
        out: &mut Vec<Row>,
        key: String,
        id: &str,
        name: String,
        rows: &[&Rc<OpenInstance>],
    ) {
        let open = !self.collapsed.contains(id);
        out.push(Row::Header {
            key: key.clone(),
            group: id.to_owned(),
            name,
            count: rows.len(),
            open,
        });
        if !open {
            return;
        }
        let unfolded = self.sh.groups_unfolded.contains(id);
        // Folding one row away saves nothing.
        let many = rows.len() > FIRST + 1;
        let shown = if many && !unfolded { FIRST } else { rows.len() };
        out.extend(rows.iter().take(shown).enumerate().map(|(i, instance)| Row::Instance {
            key: format!("{key}-{}-{i}", instance.location),
            instance: Rc::clone(instance),
        }));
        if many {
            out.push(Row::More {
                key: format!("{key}-more"),
                group: id.to_owned(),
                total: rows.len(),
                open: unfolded,
            });
        }
    }

    fn rows(&self) -> Vec<Row> {
        let sh = self.sh;
        let groups = by_group(sh);
        let found = |id: &str| {
            groups.iter().find(|(g, _)| g == id).map_or(&[][..], |(_, rows)| rows.as_slice())
        };
        let saved: HashSet<&str> =
            sh.saved_groups.iter().flat_map(|c| c.group_ids.iter().map(String::as_str)).collect();
        let collections: Vec<_> = sh
            .saved_groups
            .iter()
            .map(|c| {
                let ids: Vec<(&String, String)> = c
                    .group_ids
                    .iter()
                    .map(|id| (id, self.name_of(id, found(id))))
                    .filter(|(_, name)| self.matches(name))
                    .collect();
                (c, ids)
            })
            .filter(|(_, ids)| self.query.is_empty() || !ids.is_empty())
            .collect();
        let others: Vec<_> = groups
            .iter()
            .filter(|(id, _)| !saved.contains(id.as_str()))
            .map(|(id, rows)| (id, self.name_of(id, rows), rows))
            .filter(|(_, name, _)| self.matches(name))
            .collect();
        if !self.query.is_empty() && collections.is_empty() && others.is_empty() {
            return vec![Row::Message(i18n::display("side_panel.filter_no_results"))];
        }
        let mut out = Vec::new();
        if !collections.is_empty() {
            out.push(Row::Section {
                key: "saved",
                title: i18n::t("ui.shell.saved_groups", "Saved groups"),
            });
            for (collection, ids) in collections {
                out.push(Row::Collection {
                    id: collection.id.clone(),
                    name: collection.name.clone(),
                    count: ids.len(),
                });
                for (id, name) in ids {
                    let key = format!("saved-{}-{id}", collection.id);
                    self.push_group(&mut out, key, id, name, found(id));
                }
            }
        }
        out.push(Row::Section {
            key: "other",
            title: i18n::display("saved_group_favorites.sidebar_other"),
        });
        for (id, name, rows) in &others {
            self.push_group(&mut out, format!("group-{id}"), id, name.clone(), rows);
        }
        if others.is_empty() {
            if !sh.groups_error.is_empty() {
                out.push(Row::Message(sh.groups_error.clone()));
            } else if sh.groups_loaded {
                out.push(Row::Message(i18n::display("saved_group_favorites.sidebar_no_active")));
            } else {
                out.push(Row::Message(i18n::t("ui.shell.loading", "Loading…")));
            }
        }
        out
    }
}

/// Folds or unfolds one group, and remembers it.
fn toggle_group(s: &mut State, id: &str) {
    let ids = slice::edit(s, |sh| {
        if !sh.collapsed.remove(id) {
            sh.collapsed.insert(id.to_owned());
        }
        sh.collapsed.iter().cloned().collect::<Vec<_>>()
    });
    crate::shell::config::set_list(s, super::prefs::COLLAPSED_GROUPS, &ids);
}

fn header(k: &Kit, key: String, group: &str, name: &str, count: usize, open: bool) -> El {
    let label = i18n::t("ui.dock.view_group", "View group");
    let (id, title) = (group.to_owned(), name.to_owned());
    let view = IconButton::new(&icons::USERS_ROUND)
        .variant(IconButtonVariant::GhostMuted)
        .label(format!("{label}: {name}"))
        .help(label)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::Group, &id, &title, tx);
        })
        .build(k)
        .key(format!("{key}-view"));
    // A group with nothing open has nothing to fold, so a press shows the group.
    let base = super::rows::header(k, key, name, Some(count), open && count > 0);
    let (id, title) = (group.to_owned(), name.to_owned());
    let base = if count == 0 {
        base.on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::Group, &id, &title, tx);
        })
    } else {
        base.on_press(move |s: &mut State| toggle_group(s, &id))
    };
    row().w_full().items_center().child(base.grow(1.0).w(0.0)).child(view)
}

fn more(k: &Kit, key: String, group: &str, total: usize, open: bool) -> El {
    let label = if open {
        i18n::t("ui.groups.show_fewer", "Show fewer")
    } else {
        i18n::t("ui.groups.show_all", "Show all ({count})").replace("{count}", &total.to_string())
    };
    let id = group.to_owned();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .expanded(open)
        .w_full()
        .h(30.0)
        // Under the names above it.
        .pl(8.0 + PICTURE.0 + 8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| {
            slice::edit(s, |sh| {
                if !sh.groups_unfolded.remove(&id) {
                    sh.groups_unfolded.insert(id.clone());
                }
            });
        })
        .child(text(label).font(k.ty.small_medium).color(k.c.text_muted))
}

fn picture(s: &State, k: &Kit, url: &str) -> El {
    let base = el().size(PICTURE.0, PICTURE.1).clip_rounded(6.0).fill(k.c.surface_raised);
    match s.ui.images.get(&s.backend, url, PICTURE.0) {
        Some(pixels) => base.pixels_fit(&pixels, rune::SurfaceFit::Fill),
        None => base.center().child(icon(&icons::GLOBE, 14.0).color(k.c.icon_muted)),
    }
}

/// The heading names the group, so a row is about the place: the world, who may
/// enter and how full it is.
fn instance_row(s: &State, k: &Kit, key: String, instance: &OpenInstance) -> El {
    let world = super::groups_data::world_name(s, instance);
    let mut line = slice::read(s, |sh| super::text::entry(sh, &instance.location));
    if instance.age_gated {
        line.push("18+".to_owned());
    }
    let (line, count) = (line.join(" · "), instance.head_count());
    let (id, title) = (instance.world_id.clone(), world.clone());
    let location = instance.location.clone();
    row()
        .key(key)
        .role("button")
        .label(format!("{world}, {line}, {count}"))
        .w_full()
        .h(44.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::World, &id, &title, tx);
        })
        .on_secondary_press(move |s: &mut State, at, _tx| {
            let target = Target::Instance(location.clone());
            slice::edit(s, |sh| sh.context = Some(Context { target, at }));
        })
        .child(picture(s, k, &instance.picture))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(text(world).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                .child(text(line).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
        .child(text(count).font(k.ty.small).color(if instance.full() { k.c.text_faint } else { k.c.text_muted }))
}

fn draw(s: &State, k: &Kit, item: &Row) -> El {
    match item {
        Row::Section { title, .. } => row()
            .key(item.key())
            .w_full()
            .h(30.0)
            .px(8.0)
            .items_center()
            .child(text(title.clone()).font(k.ty.small_medium).color(k.c.text_faint)),
        Row::Collection { name, count, .. } => row()
            .key(item.key())
            .w_full()
            .h(26.0)
            .px(12.0)
            .items_center()
            .child(text(name.clone()).font(k.ty.small).color(k.c.text_muted).truncate())
            .child(spacer())
            .child(text(count.to_string()).font(k.ty.small).color(k.c.text_faint)),
        Row::Header { key, group, name, count, open } => {
            header(k, key.clone(), group, name, *count, *open)
        }
        Row::Instance { key, instance } => instance_row(s, k, key.clone(), instance),
        Row::More { key, group, total, open } => more(k, key.clone(), group, *total, *open),
        Row::Message(message) => row()
            .key("message")
            .w_full()
            .padding(12.0)
            .justify_center()
            .child(text(message.clone()).font(k.ty.ui).color(k.c.text_muted).wrap()),
    }
}

/// The whole tab.
pub fn list(s: &State, k: &Kit) -> El {
    let query = s.side_panel_filter.text.trim().to_lowercase();
    let rows = Rc::new(slice::read(s, |sh| {
        Source { sh, collapsed: &sh.collapsed, query: &query }.rows()
    }));
    if rows.is_empty() {
        return ui::empty(k, &icons::USERS_ROUND, "", "", None);
    }
    let (keys, built, kit) = (Rc::clone(&rows), Rc::clone(&rows), k.clone());
    col()
        .key("groups-list")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(col().key("groups-rows").w_full().px(4.0).pb(8.0).growth(rune::GrowthSpec::default()).focus_group().virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL).virtual_rows(
            rows.len(),
            40.0,
            move |_: &State, i| keys.get(i).map_or_else(String::new, Row::key).into(),
            move |s: &State, i| built.get(i).map_or_else(el, |item| draw(s, &kit, item)),
        ))
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
