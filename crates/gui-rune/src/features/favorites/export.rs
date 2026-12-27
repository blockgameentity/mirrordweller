//! Copying favorites out as CSV.

use std::collections::BTreeSet;

use rune::{col, row, text, El, ScrollSpec, Tx};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, Kit, Menu, MenuItem};
use serde_json::json;

use super::items::{self, Item};
use super::model::{self, GroupView, Src};
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;

/// `(field, CSV header)`.
pub type Field = (&'static str, &'static str);

const FRIEND: [Field; 5] = [
    ("id", "ID"),
    ("name", "Name"),
    ("status", "Status"),
    ("group", "Group"),
    ("source", "Source"),
];
const ENTITY: [Field; 6] = [
    ("id", "ID"),
    ("name", "Name"),
    ("author", "Author"),
    ("thumbnail", "Thumbnail"),
    ("group", "Group"),
    ("source", "Source"),
];

#[must_use]
pub fn fields(kind: Kind) -> &'static [Field] {
    match kind {
        Kind::Friend => &FRIEND,
        _ => &ENTITY,
    }
}

#[derive(Debug, Clone, Default)]
pub struct Export {
    pub kind: Kind,
    /// Fields the user unticked.
    pub off: BTreeSet<&'static str>,
    /// `None` is every VRChat group.
    pub remote: Option<String>,
    /// `None` is no local group.
    pub local: Option<String>,
}

pub fn open(s: &mut State, kind: Kind, tx: &mut Tx) {
    s.ui.open = None;
    if super::details::all_ids(s, kind).is_empty() {
        let said = "view.favorite.empty.no_favorites_available_to_export";
        s.ui.toasts.info(i18n::display(said));
        return;
    }
    s.features.favorites.export = Some(Export { kind, ..Export::default() });
    super::synced(s, tx);
}

#[must_use]
pub fn chosen(s: &State, export: &Export) -> Vec<Item> {
    let kind = export.kind;
    let mut items: Vec<Item> = model::remote_groups(s, kind)
        .iter()
        .filter(|group| export.remote.as_ref().is_none_or(|key| key == &group.key))
        .flat_map(|group| items::of_group(s, kind, group))
        .collect();
    if let Some(key) = &export.local {
        let local = model::local_groups(s, kind).into_iter().find(|group| &group.key == key);
        if let Some(group) = local {
            items.extend(items::of_group(s, kind, &group));
        }
    }
    items
}

#[must_use]
pub fn csv(export: &Export, items: &[Item]) -> String {
    let picked: Vec<Field> = fields(export.kind)
        .iter()
        .copied()
        .filter(|(field, _)| !export.off.contains(field))
        .collect();
    let picked = if picked.is_empty() { fields(export.kind).to_vec() } else { picked };
    let names: Vec<&str> = picked.iter().map(|(field, _)| *field).collect();
    let mut lines =
        vec![picked.iter().map(|(_, label)| *label).collect::<Vec<_>>().join(",")];
    for item in items {
        let status = if item.status_label.is_empty() {
            &item.subtitle
        } else {
            &item.status_label
        };
        let source = if item.src == Src::Local { "local" } else { "remote" };
        let row = json!({
            "id": item.id,
            "name": item.title,
            "status": status,
            "author": if item.author.is_empty() { &item.subtitle } else { &item.author },
            "thumbnail": item.image,
            "group": item.group_label,
            "source": source,
        });
        lines.push(crate::fileutils::format_csv_row(Some(&row), &names));
    }
    lines.join("\n")
}

fn edit(s: &mut State) -> Option<&mut Export> {
    s.features.favorites.export.as_mut()
}

fn close(s: &mut State) {
    s.ui.open = None;
    s.features.favorites.export = None;
}

fn pick(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    (id, none): (&'static str, String),
    groups: Vec<GroupView>,
    current: Option<&String>,
    set: fn(&mut Export, Option<String>),
) -> El {
    let shown = groups
        .iter()
        .find(|group| Some(&group.key) == current)
        .map_or_else(|| none.clone(), |group| group.label.clone());
    let trigger = Button::new(shown)
        .variant(ButtonVariant::Neutral)
        .on_press(move |s: &mut State| s.ui.toggle(id))
        .build(k)
        .key(id);
    let entry = |menu: Menu, label: String, key: Option<String>| {
        let on = key.as_ref() == current;
        menu.item(MenuItem::new(label).checked(on).on_select(move |s: &mut State| {
            s.ui.open = None;
            if let Some(export) = edit(s) {
                set(export, key.clone());
            }
        }))
    };
    let mut menu = Menu::new(id)
        .trigger(trigger)
        .open(s.ui.is_open(id))
        .on_close(|s: &mut State| s.ui.open = None);
    menu = entry(menu, none, None);
    for group in groups {
        menu = entry(menu, group.label, Some(group.key));
    }
    menu.build(k, layer)
}

/// What a tick is called; the CSV keeps its English headers.
fn field_label(field: &str, header: &str) -> String {
    match field {
        "name" => i18n::display("dialog.world.info.name"),
        "status" => i18n::display("dialog.group.label.status"),
        "group" => i18n::display("view.favorite.label.group"),
        "author" => i18n::display("dialog.world.label.author"),
        "source" => i18n::t("ui.favorites.source", "Source"),
        "thumbnail" => i18n::t("ui.favorites.thumbnail", "Thumbnail"),
        _ => header.to_owned(),
    }
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(export) = &s.features.favorites.export else { return };
    let kind = export.kind;
    let mut ticks = Vec::new();
    for (field, label) in fields(kind) {
        let field = *field;
        ticks.push(
            Checkbox::new(!export.off.contains(field))
                .label(field_label(field, label))
                .on_toggle(move |s: &mut State| {
                    if let Some(export) = edit(s) {
                        if !export.off.remove(field) {
                            export.off.insert(field);
                        }
                    }
                })
                .build(k)
                .key(format!("export-field-{field}")),
        );
    }
    let remote = pick(
        s,
        k,
        layer,
        ("export-remote", i18n::display("view.favorite.label.all_vrchat_favorites")),
        model::remote_groups(s, kind),
        export.remote.as_ref(),
        |export, key| export.remote = key,
    );
    let local = pick(
        s,
        k,
        layer,
        ("export-local", i18n::display("view.favorite.empty.no_local_group")),
        model::local_groups(s, kind),
        export.local.as_ref(),
        |export, key| export.local = key,
    );
    let items = chosen(s, export);
    let data = csv(export, &items);
    let count = format!("{} {}", i18n::number(items.len()), i18n::display("view.favorite.label.item_s"));
    let copied = data.clone();
    let preview = col()
        .key("export-preview")
        .w_full()
        .h(180.0)
        .radius(6.0)
        .border(1.0, k.c.border_muted)
        .scroll(ScrollSpec::default())
        .child(text(data).font(k.ty.mono).color(k.c.text_base).wrap().px(8.0).py(6.0));
    let buttons = row()
        .justify_end()
        .gap(8.0)
        .child(
            Button::new(i18n::display("common.actions.close"))
                .variant(ButtonVariant::Neutral)
                .on_press(close)
                .build(k),
        )
        .child(
            Button::new(i18n::display("common.actions.copy"))
                .variant(ButtonVariant::Contrast)
                .icon(&crate::ui::icons::COPY)
                .on_press_tx(move |s: &mut State, tx| {
                    tx.copy(copied.clone());
                    let said = "view.favorite.success.copied_favorite_export_data";
                    s.ui.toasts.success(i18n::display(said));
                })
                .build(k)
                .key("export-copy"),
        );
    let body = col()
        .px(16.0)
        .py(16.0)
        .gap(12.0)
        .child(crate::ui::ticks(ticks))
        .child(row().gap(8.0).flex_wrap().child(remote).child(local))
        .child(text(count).font(k.ty.small).color(k.c.text_muted))
        .child(preview)
        .child(buttons);
    let review = "view.favorite.label.review_the_csv_content_before_copying_it_to_the_clipboard";
    Dialog::new("favorite-export", i18n::display("view.favorite.action.export_favorite"))
        .open(true)
        .description(i18n::display(review))
        .width(520.0)
        .fit()
        .child(body)
        .on_close(close)
        .build(k, layer);
}
