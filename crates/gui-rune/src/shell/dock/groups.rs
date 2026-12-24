//! The Groups tab: saved collections first, then every other group with an
//! open instance.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use rune::{El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::Kit;

use super::open_instance::OpenInstance;
use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice::{self, Context, Shell, Target};
use crate::state::State;
use crate::ui::{self, icons};

/// How large a heading draws its group.
const FACE: f32 = 26.0;
/// How large a row draws its world.
const PICTURE: (f32, f32) = (44.0, 32.0);

#[derive(Debug, Clone)]
enum Row {
    Section { key: &'static str, title: String },
    Collection { id: String, name: String, count: usize },
    Header { key: String, group: String, name: String, count: usize, open: bool },
    Instance { key: String, instance: Rc<OpenInstance> },
    Message(String),
}

impl Row {
    fn key(&self) -> String {
        match self {
            Self::Section { key, .. } => format!("section-{key}"),
            Self::Collection { id, .. } => format!("collection-{id}"),
            Self::Header { key, .. } | Self::Instance { key, .. } => key.clone(),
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

pub(super) type Group<'a> = (String, Vec<&'a Rc<OpenInstance>>);

/// Groups in the user's own order, then the rest by name; in each, the liveliest
/// instance that still has room first.
pub(super) fn by_group(sh: &Shell) -> Vec<Group<'_>> {
    let mut found: BTreeMap<&str, Vec<&Rc<OpenInstance>>> = BTreeMap::new();
    for instance in visible(sh) {
        found.entry(&instance.group).or_default().push(instance);
    }
    let order: HashMap<&str, usize> = sh
        .group_order
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut groups: Vec<Group<'_>> = found.into_iter().map(|(id, rows)| (id.to_owned(), rows)).collect();
    for (_, rows) in &mut groups {
        rows.sort_by_key(|it| (it.full(), Reverse(it.users)));
    }
    groups.sort_by_cached_key(|(id, rows)| {
        let place = order.get(id.as_str()).copied().unwrap_or(usize::MAX);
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
        out.extend(rows.iter().enumerate().map(|(i, instance)| Row::Instance {
            key: format!("{key}-{}-{i}", instance.location),
            instance: Rc::clone(instance),
        }));
    }

    fn rows(&self) -> Vec<Row> {
        let sh = self.sh;
        let groups = by_group(sh);
        let by_id: HashMap<&str, &[&Rc<OpenInstance>]> = groups
            .iter()
            .map(|(g, rows)| (g.as_str(), rows.as_slice()))
            .collect();
        let found = |id: &str| by_id.get(id).copied().unwrap_or(&[]);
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

/// A group's own picture, as it is known everywhere else.
fn face(s: &State, k: &Kit, group: &str) -> El {
    let url = slice::read(s, |sh| super::groups_data::icon_of(sh, group));
    crate::ui::group_icon(s, k, &url, FACE)
}

/// A group: its picture and name open it, the arrow at the end folds its instances.
fn header(s: &State, k: &Kit, key: &str, (group, name): (&str, &str), count: usize, open: bool) -> El {
    let (id, title) = (group.to_owned(), name.to_owned());
    let who = row()
        .key(format!("{key}-view"))
        .role("button")
        .label(name.to_owned())
        .help(i18n::t("ui.dock.view_group", "View group"))
        .grow(1.0)
        .w(0.0)
        .h(36.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::Group, &id, &title, tx);
        })
        .child(face(s, k, group))
        .child(text(name.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).truncate().shrink().min_w(0.0));
    let line = row().key(key.to_owned()).w_full().pt(4.0).items_center().child(who);
    // A group with nothing open has nothing to fold.
    if count == 0 {
        return line;
    }
    let id = group.to_owned();
    let fold = row()
        .key(format!("{key}-fold"))
        .role("button")
        .label(format!("{name}, {count}"))
        .expanded(open)
        .h(28.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| toggle_group(s, &id))
        .child(text(count.to_string()).font(k.ty.small_medium).color(k.c.text_muted))
        .child(ui::motion::chevron(open, 14.0, k.c.icon_muted));
    line.child(fold)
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
            header(s, k, key, (group, name), *count, *open)
        }
        Row::Instance { key, instance } => instance_row(s, k, key.clone(), instance),
        Row::Message(message) => row()
            .key("message")
            .w_full()
            .padding(12.0)
            .justify_center()
            .child(text(message.clone()).font(k.ty.ui).color(k.c.text_muted).wrap()),
    }
}

struct GroupsCache {
    version: u64,
    sh_rev: u64,
    query: String,
    lang: &'static str,
    rows: Rc<Vec<Row>>,
}

thread_local! {
    static GROUPS_CACHE: RefCell<(u64, Option<GroupsCache>)> = const { RefCell::new((0, None)) };
}

fn cached_rows(s: &State) -> (u64, Rc<Vec<Row>>) {
    let sh_rev = slice::read(s, |sh| sh.rev);
    let raw_query = s.side_panel_filter.text.as_str();
    let lang = i18n::language();
    GROUPS_CACHE.with(|cell| {
        let mut guard = cell.borrow_mut();
        if let Some(cached) = guard.1.as_ref() {
            if cached.sh_rev == sh_rev && cached.lang == lang && cached.query == raw_query {
                return (cached.version, Rc::clone(&cached.rows));
            }
        }
        guard.0 = guard.0.wrapping_add(1);
        let version = guard.0;
        let query = raw_query.trim().to_lowercase();
        let rows = Rc::new(slice::read(s, |sh| {
            Source { sh, collapsed: &sh.collapsed, query: &query }.rows()
        }));
        guard.1 = Some(GroupsCache {
            version,
            sh_rev,
            query: raw_query.to_owned(),
            lang,
            rows: Rc::clone(&rows),
        });
        (version, rows)
    })
}

/// The whole tab.
pub fn list(s: &State, k: &Kit) -> El {
    let (rows_ver, rows) = cached_rows(s);
    if rows.is_empty() {
        return ui::empty(k, &icons::USERS_ROUND, "", "", None);
    }
    let (keys, built, kit) = (Rc::clone(&rows), Rc::clone(&rows), k.clone());
    let version = (
        rows_ver,
        s.ui.images.revision(),
        s.dark,
        s.zoom.to_bits(),
        s.store.closed.revision,
        s.features.now.info.revision,
    );
    col()
        .key("groups-list")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("groups-rows")
                .w_full()
                .px(4.0)
                .pb(8.0)
                .growth(rune::GrowthSpec::default())
                .focus_group()
                .virtual_overscan(crate::ui::AHEAD, crate::ui::REFILL)
                .virtual_rows(
                    rows.len(),
                    40.0,
                    move |_: &State, i| keys.get(i).map_or_else(String::new, Row::key).into(),
                    move |s: &State, i| built.get(i).map_or_else(el, |item| draw(s, &kit, item)),
                )
                .virtual_rows_version(version),
        )
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
