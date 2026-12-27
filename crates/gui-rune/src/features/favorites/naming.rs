//! The dialog that names a new group or renames one.

use rune::{col, row, El, TextEdit};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, TextInput};

use super::groups;
use super::model::{Src, KINDS};
use super::pagestate::Naming;
use crate::favorites::Kind;
use crate::i18n;
use crate::state::State;

fn close(s: &mut State) {
    for page in &mut s.features.favorites.pages {
        page.naming = None;
    }
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    for kind in KINDS {
        if let Some(naming) = &s.features.favorites.pages[kind as usize].naming {
            dialog(k, layer, kind, naming);
        }
    }
}

fn dialog(k: &Kit, layer: &mut Vec<El>, kind: Kind, naming: &Naming) {
    let (title, action) = match (naming.src, &naming.group) {
        (_, None) => ("view.favorite.worlds.new_group", "view.my_avatars.action.add"),
        (Src::Local, _) => {
            ("view.favorites.modal.rename_local_favorite_group", "common.actions.save")
        }
        _ => (
            "view.favorites.modal.change_favorite_group_name",
            "view.favorites.modal.change",
        ),
    };
    let hint = if naming.src == Src::Remote {
        "view.favorites.modal.enter_the_new_display_name"
    } else {
        "view.favorites.modal.enter_the_new_local_group_name"
    };
    let field = TextInput::new(&naming.text)
        .width(None)
        .placeholder(i18n::display(hint))
        .on_edit(move |s: &mut State| -> &mut TextEdit {
            let page = &mut s.features.favorites.pages[kind as usize];
            &mut page
                .naming
                .get_or_insert_with(|| Naming {
                    src: Src::Local,
                    group: None,
                    text: TextEdit::default(),
                })
                .text
        })
        .on_submit(move |s: &mut State, tx| groups::submit_naming(s, kind, tx))
        .build(k)
        .key("favorite-group-name");
    let buttons = row()
        .justify_end()
        .gap(8.0)
        .child(
            Button::new(i18n::display("common.actions.cancel"))
                .variant(ButtonVariant::Neutral)
                .on_press(close)
                .build(k),
        )
        .child(
            Button::new(i18n::display(action))
                .variant(ButtonVariant::Contrast)
                .on_press_tx(move |s: &mut State, tx| groups::submit_naming(s, kind, tx))
                .build(k)
                .key("favorite-group-save"),
        );
    Dialog::new("favorite-naming", i18n::display(title))
        .open(true)
        .width(400.0)
        .fit()
        .child(col().px(16.0).py(16.0).gap(12.0).child(field).child(buttons))
        .on_close(close)
        .build(k, layer);
}
