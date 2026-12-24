//! Drawing the edit dialog.

use rune::{col, row, text, El, ScrollSpec};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, Kit, TextInput};

use super::edit::{self, Edit};
use super::model::{self, GroupView};
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::icons;

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(edit) = &s.features.favorites.edit else { return };
    let body = col()
        .gap(16.0)
        .px(20.0)
        .py(16.0)
        .child(remote(s, k, edit))
        .child(local(s, k, edit))
        .child(
            row().justify_end().child(
                Button::new(i18n::display("common.actions.close"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(close)
                    .build(k),
            ),
        );
    let title = if edit.name.is_empty() {
        i18n::display("view.favorite.label.vrchat_favorites")
    } else {
        edit.name.clone()
    };
    Dialog::new("favorites-edit", title)
        .open(true)
        .width(420.0)
        .fit()
        .child(col().shrink().min_h(0.0).max_h(crate::ui::DIALOG_BODY).scroll(ScrollSpec::default()).child(body))
        .on_close(close)
        .build(k, layer);
}

fn close(s: &mut State) {
    s.features.favorites.edit = None;
}

fn heading(k: &Kit, label: String) -> El {
    text(label).font(k.ty.small_medium).color(k.c.text_muted)
}

fn remote(s: &State, k: &Kit, edit: &Edit) -> El {
    let (groups, current) = edit::remote_choices(s, edit.kind, &edit.id);
    let mut list = col()
        .gap(8.0)
        .child(heading(k, i18n::display("view.favorite.label.vrchat_favorites")));
    if groups.is_empty() {
        let note = i18n::display("view.favorite.empty.no_favorite_groups_loaded");
        return list.child(text(note).font(k.ty.body).color(k.c.text_muted));
    }
    for group in groups {
        let on = current.as_deref() == Some(group.key.as_str());
        list = list.child(remote_row(k, edit, group, on));
    }
    list
}

fn remote_row(k: &Kit, edit: &Edit, group: GroupView, on: bool) -> El {
    let full = group.capacity > 0 && group.count >= group.capacity;
    let key = group.key.clone();
    Checkbox::new(on)
        .label(format!("{} ({})", group.label, group.counted()))
        .disabled(edit.busy || (full && !on))
        .on_toggle(move |s: &mut State| edit::pick_remote(s, &key))
        .build(k)
        .key(format!("favorite-remote-{}", group.key))
}

fn local(s: &State, k: &Kit, edit: &Edit) -> El {
    let title = if edit.kind == Kind::Avatar {
        "dialog.favorite.local_avatar_favorites"
    } else {
        "dialog.favorite.local_favorites"
    };
    let mut list = col().gap(8.0).child(heading(k, i18n::display(title)));
    let kept = &s.features.favorites.local[edit.kind as usize];
    match &kept.load {
        Load::Idle | Load::Loading => {
            let note = i18n::t("ui.favorites.loading", "Loading…");
            return list.child(text(note).font(k.ty.body).color(k.c.text_muted));
        }
        Load::Failed(error) => {
            return list.child(text(error.clone()).font(k.ty.body).color(k.c.danger.fg));
        }
        Load::Ready => {}
    }
    for group in model::local_groups(s, edit.kind) {
        let on = kept.has(&group.key, &edit.id);
        let id: i64 = group.key.parse().unwrap_or_default();
        list = list.child(
            Checkbox::new(on)
                .label(format!("{} ({})", group.label, group.count))
                .on_toggle(move |s: &mut State| edit::toggle_local(s, id))
                .build(k)
                .key(format!("favorite-local-{}", group.key)),
        );
    }
    if kept.groups.is_empty() {
        list = list.child(
            Checkbox::new(false)
                .label(format!("{} (0)", crate::i18n::display("nav_tooltip.favorites")))
                .on_toggle(edit::add_to_default)
                .build(k),
        );
    }
    list.child(new_group(k, edit))
}

fn new_group(k: &Kit, edit: &Edit) -> El {
    let label = i18n::display("view.favorite.worlds.new_group");
    if !edit.naming {
        return row().child(
            Button::new(&label)
                .variant(ButtonVariant::Neutral)
                .icon(&icons::PLUS)
                .on_press(|s: &mut State| {
                    if let Some(edit) = &mut s.features.favorites.edit {
                        edit.naming = true;
                    }
                })
                .build(k),
        );
    }
    let field = TextInput::new(&edit.new_group)
        .placeholder(i18n::display("view.favorites.modal.enter_the_new_local_group_name"))
        .on_edit(|s: &mut State| {
            &mut s.features.favorites.edit.get_or_insert_with(Edit::default).new_group
        })
        .on_submit(edit::submit_new_group)
        .build(k);
    row().gap(8.0).items_center().child(field.grow(1.0).min_w(0.0)).child(
        Button::new(&label)
            .variant(ButtonVariant::Neutral)
            .on_press_tx(edit::submit_new_group)
            .build(k),
    )
}
