//! The bar over a selection: count, select all, favorites and delete.

use rune::{El, el, text};
use rune_kit::{Button, ButtonVariant, Kit, Progress};

use super::state::Place;
use super::{actions, tiles};
use crate::features::media::counted;
use crate::gallery::Tab;
use crate::i18n::{self, display};
use crate::state::State;
use crate::ui;

/// Count, select all, and what can be done with the selection.
pub fn bar(s: &State, k: &Kit, place: Place) -> Option<El> {
    let Place::Files(tab) = place else { return None };
    let gallery = &s.features.gallery;
    if let Some(progress) = &gallery.deleting {
        let words = i18n::display_with(
            "view.tools.gallery_selection.deleting_progress",
            &[("done", &progress.done.to_string()), ("total", &progress.total.to_string())],
        );
        return Some(ui::filter_bar([
            text(words).font(k.ty.ui).color(k.c.text_base),
            el().w(200.0).child(
                Progress::new(Some(progress.done as f32 / progress.total.max(1) as f32)).build(k),
            ),
            el().grow(1.0),
            Button::new(i18n::t("common.actions.cancel", "Cancel"))
                .variant(ButtonVariant::Neutral)
                .on_press(actions::cancel_delete)
                .build(k)
                .key("delete-cancel"),
        ]));
    }
    if gallery.selected.is_empty() {
        return None;
    }
    let (ids, held) = actions::deletable(s, tab);
    let all = tiles::visible(s, place).len() == gallery.selected.len();
    let selected: Vec<String> = gallery.selected.iter().cloned().collect();
    let button = |key: &str, label: String| Button::new(label).variant(ButtonVariant::Neutral).key_owned(key);
    let mut children = vec![
        text(counted("view.tools.gallery_selection.count", selected.len()))
            .font(k.ty.body_medium)
            .color(k.c.text_base),
        button("select-all", display(if all {
            "view.tools.gallery_selection.deselect_all"
        } else {
            "view.tools.gallery_selection.select_all"
        }))
        .press(k, move |s| select_all(s, place, !all)),
        button("select-clear", i18n::display("common.actions.clear"))
            .press(k, |s| s.features.gallery.clear_selection()),
        el().grow(1.0),
    ];
    if tab == Tab::Prints {
        let marked = selected.clone();
        children.push(button("favorite", display("view.tools.prints_favorites.favorite"))
            .press(k, move |s| actions::set_favorite(s, marked.clone(), true)));
        children.push(button("unfavorite", display("view.tools.prints_favorites.unfavorite"))
            .press(k, move |s| actions::set_favorite(s, selected.clone(), false)));
    }
    let label = if held > 0 {
        counted("view.tools.gallery_selection.delete_unlocked", ids.len())
    } else {
        i18n::t("common.actions.delete", "Delete")
    };
    let help = if ids.is_empty() {
        display("view.tools.gallery_selection.delete_locked")
    } else {
        label.clone()
    };
    let delete = Button::new(label)
        .help(help)
        .variant(ButtonVariant::Danger)
        .disabled(ids.is_empty())
        .on_press(move |s: &mut State| actions::confirm_delete_selected(s, tab))
        .build(k)
        .key("delete-selected");
    children.push(delete);
    Some(ui::filter_bar(children).flex_wrap())
}

struct Quiet(Button, String);

trait KeyOwned {
    fn key_owned(self, key: &str) -> Quiet;
}

impl KeyOwned for Button {
    fn key_owned(self, key: &str) -> Quiet {
        Quiet(self, key.to_owned())
    }
}

impl Quiet {
    fn press(self, k: &Kit, act: impl Fn(&mut State) + 'static) -> El {
        self.0.on_press(act).build(k).key(self.1)
    }
}

fn select_all(s: &mut State, place: Place, on: bool) {
    let shown = tiles::visible(s, place);
    let Some(shelf) = s.features.gallery.shelf(place) else { return };
    let ids: Vec<String> =
        shown.iter().filter_map(|&at| shelf.items.get(at)).map(|item| item.id.clone()).collect();
    s.features.gallery.clear_selection();
    if on {
        s.features.gallery.selected.extend(ids);
    }
}

