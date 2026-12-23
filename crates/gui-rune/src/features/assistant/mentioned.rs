//! The people and worlds the last answer named.

use rune::{El, ScrollSpec, col, icon, row, text};
use rune_kit::Kit;

use super::wire::Entity;
use crate::entitydialog::Kind;
use crate::i18n;
use crate::state::State;
use crate::ui::{self, icons};

fn entry(s: &State, k: &Kit, entity: &Entity) -> El {
    let user = entity.kind == "user";
    let kind = if user { Kind::User } else { Kind::World };
    let friend = user.then(|| s.store.roster.friends.get(&entity.id)).flatten();
    let name = match friend {
        Some(friend) => friend.name.clone(),
        None if entity.display_name.is_empty() => entity.id.clone(),
        None => entity.display_name.clone(),
    };
    let (id, title) = (entity.id.clone(), name.clone());
    let face = match friend {
        Some(friend) => ui::avatar(s, k, friend, 28.0),
        None => col()
            .size(28.0, 28.0)
            .radius(14.0)
            .center()
            .fill(k.c.surface_raised)
            .child(
                icon(if user { &icons::USERS } else { &icons::GLOBE }, 14.0)
                    .color(k.c.icon_faint),
            ),
    };
    let detail = friend.map(|f| {
        if f.status_text.is_empty() {
            f.status.clone()
        } else {
            f.status_text.clone()
        }
    });
    let mut words = col()
        .grow(1.0)
        .w(0.0)
        .child(text(name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate());
    if let Some(detail) = detail.filter(|d| !d.is_empty()) {
        words = words.child(text(detail).font(k.ty.small).color(k.c.text_muted).truncate());
    }
    row()
        .key(format!("entity-{}", entity.id))
        .role("button")
        .label(name)
        .focusable(true)
        .w_full()
        .h(44.0)
        .px(6.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| crate::shell::inspect(s, kind, &id, &title, tx))
        .child(face)
        .child(words)
}

pub fn build(s: &State, k: &Kit, width: f32) -> El {
    let entities = s.features.assistant.chat.transcript().map_or(&[][..], |t| &t.entities);
    let mut list = col().w_full().px(6.0).pb(8.0).gap(2.0);
    if entities.is_empty() {
        list = list.child(
            text(i18n::display("assistant.entities_empty"))
                .font(k.ty.small)
                .color(k.c.text_muted)
                .wrap()
                .px(6.0)
                .py(12.0),
        );
    }
    list = list.children(entities.iter().map(|entity| entry(s, k, entity)));
    col()
        .key("assistant-entities")
        .w(width)
        .h_full()
        .min_h(0.0)
        .border_sides([0.0, 0.0, 0.0, 1.0], k.c.border_muted)
        .child(
            text(i18n::display("assistant.entities_title"))
                .font(k.ty.small_medium)
                .color(k.c.text_faint)
                .padding(12.0),
        )
        .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list))
}
