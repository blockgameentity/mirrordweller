//! The history as two-line rows, where a phone has no room for the table.

use rune::El;
use rune_kit::Kit;

use super::model::Entry;
use super::{data, menus, name_of, page};
use crate::features::people::{host, phone};
use crate::state::State;
use crate::ui;

pub fn list(s: &State, k: &Kit) -> El {
    let kit = k.clone();
    ui::rows(
        "friend-log-table",
        s.features.people.log.shown.len(),
        phone::HEIGHT,
        |s: &State, at| s.features.people.log.row(at).map_or_else(String::new, Entry::key).into(),
        move |s: &State, at| s.features.people.log.row(at).map_or_else(rune::el, |entry| line(s, &kit, entry, at)),
    )
}

fn line(s: &State, k: &Kit, entry: &Entry, at: usize) -> El {
    let what = match entry.r#type.as_str() {
        "TrustLevel" => {
            let [before, after] =
                [&entry.previous_trust_level, &entry.trust_level].map(|rank| crate::trust::rank_name(rank));
            format!("{before} \u{2192} {after}")
        }
        kind => menus::type_label(kind),
    };
    let record = phone::Record {
        label: name_of(s, entry),
        glyph: (page::type_icon(&entry.r#type), k.c.icon_muted),
        title: page::person(s, k, entry),
        about: [what, host::when(&entry.created_at)],
        action: Some(page::delete_button(s, k, entry)),
    };
    let (key, menu_key) = (entry.key(), entry.key());
    let out = phone::line(
        k,
        record,
        move |s, tx| page::open_person(s, &key, tx),
        Some(move |s: &mut State, press| s.features.people.log.menu = Some((menu_key.clone(), press))),
    );
    let log = &s.features.people.log;
    // Reaching the last row asks for the page before it.
    if at + 1 == log.shown.len() && log.has_more && !log.older_failed {
        return out.on_visible(|s: &mut State, visible, _| {
            if visible {
                data::load_older(s);
            }
        });
    }
    out
}
