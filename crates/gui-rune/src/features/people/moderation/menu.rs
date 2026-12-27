//! What a right-click on a moderation offers: the person, narrower lists and lifting it.

use rune::{El, PointerPress, Tx};
use rune_kit::{Kit, MenuItem, context_menu};

use super::{data, page, refilter};
use crate::i18n;
use crate::moderation::{Row, TYPES, row_key};
use crate::state::State;
use crate::ui::icons;

pub fn open(s: &mut State, key: String, press: PointerPress) {
    s.features.people.moderation.menu = Some((key, press));
}

fn item(label: String, act: impl Fn(&mut State, &mut Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        s.features.people.moderation.menu = None;
        act(s, tx);
    })
}

fn named(key: &str, value: &str) -> String {
    i18n::display_with(key, &[("value", value)])
}

/// The types left when `kind` is hidden; none when that would show everything again.
pub(super) fn without(chosen: &[String], kind: &str) -> Vec<String> {
    let current: Vec<String> =
        if chosen.is_empty() { TYPES.iter().map(|&it| it.to_owned()).collect() } else { chosen.to_vec() };
    current.into_iter().filter(|it| it != kind).collect()
}

pub fn entry(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let moderation = &s.features.people.moderation;
    let open = moderation.menu.as_ref();
    let press = open.map(|(_, press)| *press);
    let row = open.and_then(|(key, _)| moderation.by_key(key));
    let anchor = rune::el().key("moderation-row-anchor");
    let mut menu = context_menu("moderation-row", anchor, press.filter(|_| row.is_some()))
        .on_close(|s: &mut State| s.features.people.moderation.menu = None);
    if let Some(row) = row {
        for item in items(s, row) {
            menu = match item {
                Some(item) => menu.item(item),
                None => menu.separator(),
            };
        }
    }
    menu.build(k, layer)
}

/// The entries; `None` is a line between two groups.
fn items(s: &State, row: &Row) -> Vec<Option<MenuItem>> {
    let key = row_key(row);
    let (open, lift) = (key.clone(), key);
    let name = page::target_name(row).to_owned();
    let label = page::type_label(&row.moderation_type);
    let kind = row.moderation_type.clone();
    let only = kind.clone();
    let rest = without(&s.features.people.moderation.types, &kind);
    let mut out = vec![
        Some(
            item(i18n::display("common.actions.view_profile"), move |s, tx| page::open_target(s, &open, tx))
                .icon(&icons::USER)
                .disabled(row.target_user_id.is_empty()),
        ),
        None,
        Some(item(named("table.filter_action.only_user", &name), {
            let name = name.clone();
            move |s, _| {
                s.features.people.moderation.search = rune::TextEdit::new(name.clone());
                refilter(s);
            }
        }).icon(&icons::FILTER)),
        Some(item(named("table.filter_action.only_type", &label), move |s, _| {
            page::set_types(s, vec![only.clone()]);
        }).icon(&icons::FILTER)),
    ];
    // Hiding the only chosen type would mean "all types" again.
    if !rest.is_empty() {
        let hide = named("table.filter_action.exclude_type", &label);
        out.push(Some(item(hide, move |s, _| page::set_types(s, rest.clone())).icon(&icons::EYE_OFF)));
    }
    // Only your own moderations can be lifted.
    if row.source_user_id == s.store.me() {
        out.push(None);
        out.push(Some(
            item(i18n::display("common.actions.delete"), move |s, tx| data::ask_delete(s, &lift, tx))
                .icon(&icons::TRASH2)
                .danger(true),
        ));
    }
    out
}
