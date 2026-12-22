//! The Groups tab: saved collections first, then every other group with an
//! open instance.

use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

use rune::{El, ScrollSpec, col, el, icon, row, spacer, text};
use rune_kit::Kit;
use serde_json::Value;

use super::groups_data::location_of;
use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice::{self, Context, Shell, Target};
use crate::state::State;
use crate::ui::{self, icons};

#[derive(Debug, Clone)]
enum Row {
    Section { key: &'static str, title: String },
    Collection { id: String, name: String, count: usize },
    Header { key: String, group: String, name: String, count: usize, open: bool },
    Instance { key: String, instance: Rc<Value> },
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

fn str_at<'a>(value: &'a Value, pointers: &[&str]) -> Option<&'a str> {
    pointers
        .iter()
        .filter_map(|p| value.pointer(p).and_then(Value::as_str))
        .find(|found| !found.trim().is_empty())
}

fn number_at(value: &Value, pointers: &[&str]) -> Option<u64> {
    pointers.iter().find_map(|p| value.pointer(p).and_then(Value::as_u64))
}

pub(super) fn group_id(instance: &Value) -> Option<&str> {
    str_at(instance, &["/group/id", "/group/groupId", "/instance/group/id", "/groupId", "/ownerId"])
        .filter(|id| id.starts_with("grp_"))
}

pub(super) fn group_name(instance: &Value) -> Option<&str> {
    str_at(instance, &["/group/name", "/instance/group/name", "/groupName", "/name"])
}

pub(super) fn icon_url(instance: &Value) -> &str {
    str_at(
        instance,
        &[
            "/group/iconUrl",
            "/group/icon",
            "/group/thumbnailUrl",
            "/group/imageUrl",
            "/group/bannerUrl",
            "/instance/group/iconUrl",
            "/groupIconUrl",
            "/iconUrl",
            "/thumbnailUrl",
        ],
    )
    .unwrap_or_default()
}

fn closed(instance: &Value) -> bool {
    ["/active", "/instance/active"]
        .iter()
        .any(|p| instance.pointer(p).and_then(Value::as_bool) == Some(false))
        || str_at(instance, &["/closedAt", "/instance/closedAt"]).is_some()
}

fn age_gated(instance: &Value) -> bool {
    ["/ageGate", "/instance/ageGate"]
        .iter()
        .any(|p| instance.pointer(p).is_some_and(|v| v.as_bool() == Some(true)))
        || location_of(instance).contains("~ageGate")
}

fn users(instance: &Value) -> Option<u64> {
    number_at(instance, &["/userCount", "/n_users", "/instance/userCount", "/instance/n_users"])
}

pub(super) fn visible<'a>(instances: &'a [Value], show_age_gated: bool, hide_empty: bool) -> Vec<&'a Value> {
    instances
        .iter()
        .filter(|it| !closed(it))
        .filter(|it| show_age_gated || !age_gated(it))
        .filter(|it| !hide_empty || users(it).is_some_and(|n| n > 0))
        .collect()
}

/// Groups in the user's own order, then the rest by name.
fn by_group<'a>(instances: &[&'a Value], order: &[String]) -> Vec<(String, Vec<&'a Value>)> {
    let mut groups: Vec<(String, Vec<&Value>)> = Vec::new();
    for instance in instances {
        let Some(id) = group_id(instance) else { continue };
        match groups.iter_mut().find(|(found, _)| found == id) {
            Some((_, rows)) => rows.push(instance),
            None => groups.push((id.to_owned(), vec![instance])),
        }
    }
    groups.sort_by_cached_key(|(id, rows)| {
        let place = order.iter().position(|it| it == id).unwrap_or(usize::MAX);
        let name = rows.first().and_then(|it| group_name(it)).unwrap_or(id).to_lowercase();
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

    fn name_of(&self, id: &str, rows: &[&Value]) -> String {
        self.sh
            .group_names
            .get(id)
            .map(String::as_str)
            .or_else(|| rows.first().and_then(|it| group_name(it)))
            .unwrap_or(id)
            .to_owned()
    }

    fn push_group(&self, out: &mut Vec<Row>, key: String, id: &str, name: String, rows: &[&Value]) {
        let open = !self.collapsed.contains(id);
        out.push(Row::Header {
            key: key.clone(),
            group: id.to_owned(),
            name,
            count: rows.len(),
            open,
        });
        if open {
            out.extend(rows.iter().enumerate().map(|(i, instance)| Row::Instance {
                key: format!("{key}-{}-{i}", location_of(instance)),
                instance: Rc::new((*instance).clone()),
            }));
        }
    }

    fn rows(&self) -> Vec<Row> {
        let sh = self.sh;
        let shown =
            visible(&sh.group_instances, sh.prefs.show_age_gated, sh.prefs.hide_empty_instances);
        let groups = by_group(&shown, &sh.group_order);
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
            title: i18n::t("ui.shell.other_groups", "Other active groups"),
        });
        for (id, name, rows) in &others {
            self.push_group(&mut out, format!("group-{id}"), id, name.clone(), rows);
        }
        if others.is_empty() {
            if !sh.groups_error.is_empty() {
                out.push(Row::Message(sh.groups_error.clone()));
            } else if sh.groups_loaded {
                out.push(Row::Message(i18n::t(
                    "ui.shell.no_group_instances",
                    "No other active group instances",
                )));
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
    // A group with nothing open has nothing to fold, so a press shows the group.
    let base = super::rows::header(k, key, name, Some(count), open && count > 0);
    let (id, title) = (group.to_owned(), name.to_owned());
    if count == 0 {
        base.on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::Group, &id, &title, tx);
        })
    } else {
        base.on_press(move |s: &mut State| toggle_group(s, &id))
    }
}

fn instance_row(s: &State, k: &Kit, key: String, instance: &Value) -> El {
    let location = location_of(instance);
    let id = group_id(instance).unwrap_or_default().to_owned();
    let (name, mut line) = slice::read(s, |sh| {
        let name = sh
            .group_names
            .get(&id)
            .map(String::as_str)
            .or_else(|| group_name(instance))
            .unwrap_or(&id)
            .to_owned();
        (name, super::text::place(sh, &location))
    });
    if line.is_empty() {
        line = id.clone();
    }
    let capacity = number_at(instance, &["/capacity", "/instance/capacity"]);
    let title = match (users(instance), capacity) {
        (None, None) => name.clone(),
        (users, capacity) => {
            let text = |n: Option<u64>| n.map_or_else(|| "?".to_owned(), |n| n.to_string());
            format!("{name} ({}/{})", text(users), text(capacity))
        }
    };
    let face = match s.ui.images.get(&s.backend, icon_url(instance), 30.0) {
        Some(pixels) => el().size(30.0, 30.0).radius(8.0).pixels_fit(&pixels, rune::SurfaceFit::Fill),
        None => el()
            .size(30.0, 30.0)
            .radius(8.0)
            .fill(k.c.surface_raised)
            .center()
            .child(icon(&icons::USERS_ROUND, 14.0).color(k.c.icon_muted)),
    };
    row()
        .key(key)
        .role("button")
        .label(format!("{title}, {line}"))
        .w_full()
        .h(44.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::Group, &id, &name, tx);
        })
        .on_secondary_press(move |s: &mut State, at, _tx| {
            let target = Target::Instance(location.clone());
            slice::edit(s, |sh| sh.context = Some(Context { target, at }));
        })
        .child(face)
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(text(title).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                .child(text(line).font(k.ty.small).color(k.c.text_muted).truncate()),
        )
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
        .child(col().key("groups-rows").w_full().px(4.0).pb(8.0).growth(rune::GrowthSpec::default()).virtual_rows(
            rows.len(),
            40.0,
            move |_: &State, i| keys.get(i).map_or_else(String::new, Row::key).into(),
            move |s: &State, i| built.get(i).map_or_else(el, |item| draw(s, &kit, item)),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn closed_gated_and_empty_instances_are_left_out_and_order_wins_over_name() {
        let list = [
            json!({"groupId": "grp_b", "name": "Beta", "userCount": 3}),
            json!({"groupId": "grp_a", "name": "Alpha", "userCount": 1}),
            json!({"groupId": "grp_a", "name": "Alpha", "userCount": 0}),
            json!({"groupId": "grp_c", "userCount": 2, "closedAt": "2026-01-01"}),
            json!({"groupId": "grp_d", "userCount": 2, "location": "wrld_x:1~ageGate"}),
        ];
        let shown = visible(&list, false, true);
        assert_eq!(shown.len(), 2);
        let ids = |order: &[String]| {
            by_group(&shown, order).into_iter().map(|(id, _)| id).collect::<Vec<_>>()
        };
        assert_eq!(ids(&[]), ["grp_a", "grp_b"]);
        assert_eq!(ids(&["grp_b".to_owned()]), ["grp_b", "grp_a"]);
    }
}
