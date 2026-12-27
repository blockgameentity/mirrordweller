//! The type filter, the date range and an entry's right click.

use rune::{El, Tx, row, text};
use rune_kit::{
    Button, ButtonVariant, IconButton, IconButtonVariant, Kit, MenuItem,
    context_menu,
};

use super::model::{GROUPS, is_type};
use super::{data, name_of, page};
use crate::features::people::dates::{self, Bind};
use crate::features::people::grid_menu::{anchor, menu};
use crate::features::people::host;
use crate::i18n;
use crate::state::State;
use crate::ui::date_range::Picker;
use crate::ui::icons;

pub fn type_label(kind: &str) -> String {
    if is_type(kind) {
        i18n::display(&format!("view.friend_log.filters.{kind}"))
    } else {
        kind.to_owned()
    }
}

fn all_types() -> Vec<String> {
    GROUPS.iter().flat_map(|(_, types)| types).map(|t| (*t).to_owned()).collect()
}

/// Changes the type filter, stores it and asks again.
pub fn set_types(s: &mut State, types: Vec<String>) {
    let json = serde_json::json!(types).to_string();
    host::save(s, host::TYPE_FILTERS_LOG, json);
    s.features.people.log.types = types;
    data::load(s, false);
}

pub fn types(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let chosen = &s.features.people.log.types;
    let label = i18n::display("view.friend_log.filter_placeholder");
    let label = match chosen.len() {
        0 => label,
        n => format!("{label} ({n})"),
    };
    let trigger = Button::new(label)
        .icon(&icons::LIST_FILTER)
        .variant(ButtonVariant::Neutral)
        .on_press(|s: &mut State| s.ui.toggle("log-types"))
        .build(k)
        .key("log-types-button");
    let mut menu = menu(s, "log-types".to_owned(), trigger).item(
        MenuItem::new(i18n::display("view.friend_log.all_types"))
            .checked(chosen.is_empty())
            .on_select(|s: &mut State| set_types(s, Vec::new())),
    );
    for (group, kinds) in GROUPS {
        menu = menu.separator().group_label(i18n::display(group));
        for kind in kinds {
            let on = chosen.iter().any(|t| t == kind);
            menu = menu.item(MenuItem::new(type_label(kind)).checked(on).on_select(
                move |s: &mut State| {
                    let mut types = s.features.people.log.types.clone();
                    if types.iter().any(|t| t == kind) {
                        types.retain(|t| t != kind);
                    } else {
                        types.push(kind.to_owned());
                    }
                    set_types(s, types);
                },
            ));
        }
    }
    menu.build(k, layer)
}

pub fn set_range(s: &mut State, from: String, to: String) {
    s.ui.open = None;
    let log = &mut s.features.people.log;
    (log.from, log.to) = (from, to);
    data::load(s, false);
}

pub fn dates(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let bind = Bind {
        key: "log-dates",
        chosen: |s| (&s.features.people.log.from, &s.features.people.log.to),
        picker: |s| &s.features.people.log.picker,
        edit: |s| &mut s.features.people.log.picker,
        open: |s| {
            let options = dates::options(s);
            let log = &mut s.features.people.log;
            log.picker = Picker::for_days(&log.from, &log.to, options);
        },
        clear: |s, _tx| set_range(s, String::new(), String::new()),
        apply: |s, range, _tx| {
            let (from, to) = range.days();
            set_range(s, from, to);
        },
    };
    dates::button(s, k, layer, bind)
}

/// The chip that shows the history is narrowed to one person.
pub fn target(s: &State, k: &Kit) -> Option<El> {
    let (_, name) = s.features.people.log.target.as_ref()?;
    let clear = IconButton::new(&icons::X)
        .variant(IconButtonVariant::GhostMuted)
        .label(i18n::display("common.actions.clear"))
        .help(i18n::display("common.actions.clear"))
        .on_press(|s: &mut State| {
            s.features.people.log.target = None;
            data::load(s, false);
        })
        .build(k)
        .key("log-target-clear");
    Some(
        row()
            .key("log-target")
            .gap(4.0)
            .items_center()
            .child(text(name.clone()).font(k.ty.ui).color(k.c.text_base))
            .child(clear),
    )
}

fn item(label: String, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        s.features.people.log.menu = None;
        act(s, tx);
    })
}

fn named(key: &str, value: &str) -> String {
    i18n::display_with(key, &[("value", value)])
}

pub fn entry(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let log = &s.features.people.log;
    let press = log.menu.as_ref().map(|(_, press)| *press);
    let row = log.menu.as_ref().and_then(|(key, _)| log.by_key(key));
    let mut menu = context_menu("log-row", anchor("log-row-anchor".to_owned()), press)
        .on_close(|s: &mut State| s.features.people.log.menu = None);
    if let Some(row) = row.filter(|_| press.is_some()) {
        let name = name_of(s, row);
        let (id, title) = (row.user_id.clone(), name.clone());
        let (open, delete) = (row.key(), row.key());
        let profile = item(i18n::display("common.actions.view_profile"), move |s, tx| {
            page::open_person(s, &open, tx);
        });
        menu = menu.item(profile.icon(&icons::USER)).separator().item(item(
            named("table.filter_action.only_user", &name),
            move |s, _| {
                s.features.people.log.target = Some((id.clone(), title.clone()));
                data::load(s, false);
            },
        ).icon(&icons::FILTER));
        if is_type(&row.r#type) {
            let kind = row.r#type.clone();
            let label = type_label(&kind);
            menu = menu.item(item(named("table.filter_action.only_type", &label), move |s, _| {
                set_types(s, vec![kind.clone()]);
            }).icon(&icons::FILTER));
            let current = if log.types.is_empty() { all_types() } else { log.types.clone() };
            let rest: Vec<String> = current.into_iter().filter(|t| *t != row.r#type).collect();
            // Hiding the only chosen type would mean "all types" again.
            if !rest.is_empty() {
                menu = menu.item(item(
                    named("table.filter_action.exclude_type", &label),
                    move |s, _| set_types(s, rest.clone()),
                ).icon(&icons::EYE_OFF));
            }
        }
        let remove = item(i18n::display("common.actions.delete"), move |s, tx| {
            page::ask_delete(s, &delete, tx);
        });
        menu = menu.separator().item(remove.icon(&icons::TRASH2).danger(true));
    }
    menu.build(k, layer)
}
