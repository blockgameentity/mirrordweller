//! One row of the customise dialog: a page or a folder.

use rune::{El, TextEdit, row, text};
use rune_kit::{IconButton, IconButtonVariant, Kit, MenuItem, TextInput};

use super::{change, commit_name, icon_picker, menu_button};
use crate::i18n;
use crate::shell::nav::layout::{Dashboard, Leaf};
use crate::shell::nav::{glyph, title};
use crate::shell::slice;
use crate::state::State;
use crate::ui::{icon_table, icons};

pub(super) fn tool(k: &Kit, key: String, picture: &'static rune::Icon, label: String, press: impl Fn(&mut State) + 'static) -> El {
    IconButton::new(picture)
        .variant(IconButtonVariant::GhostMuted)
        .label(label.clone())
        .help(label)
        .on_press(press)
        .build(k)
        .key(key)
}

fn arrows(k: &Kit, id: &str) -> [El; 2] {
    [true, false].map(|up| {
        let target = id.to_owned();
        let (picture, key, words) = if up {
            (&icons::ARROW_UP, "up", "side_panel.settings.custom_tabs.move_up")
        } else {
            (&icons::ARROW_DOWN, "down", "side_panel.settings.custom_tabs.move_down")
        };
        tool(k, format!("nav-{key}-{id}"), picture, i18n::display(words), move |s| {
            change(s, |layout| layout.shift(&target, up));
        })
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn item_line(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    leaf: &Leaf,
    boards: &[Dashboard],
    folders: &[(String, String)],
    inside: bool,
) -> El {
    let name = title(&leaf.key, boards);
    let picture = icon_picker(s, k, layer, &leaf.key, glyph(leaf, boards), &leaf.icon, &name);
    let into = (!folders.is_empty()).then(|| {
        let key = leaf.key.clone();
        let folders = folders.to_vec();
        let label = i18n::display("nav_menu.custom_nav.move_into_folder");
        menu_button(
            s,
            k,
            layer,
            format!("nav-into-{}", leaf.key),
            &icons::FOLDER,
            &label,
            move |mut menu| {
                for (id, folder) in folders {
                    let key = key.clone();
                    menu = menu.item(MenuItem::new(folder).on_select(move |s: &mut State| {
                        change(s, |layout| layout.move_into(&key, &id));
                    }));
                }
                menu
            },
        )
    });
    let [up, down] = arrows(k, &leaf.key);
    let key = leaf.key.clone();
    let hide = tool(
        k,
        format!("nav-hide-{}", leaf.key),
        &icons::PIN_OFF,
        i18n::display("nav_menu.custom_nav.unpin_from_nav"),
        move |s| change(s, |layout| layout.hide(&key)),
    );
    let mut line = row()
        .key(format!("nav-line-{}", leaf.key))
        .w_full()
        .h(34.0)
        
        .gap(4.0)
        .items_center()
        .child(picture)
        .child(text(name).font(k.ty.ui).color(k.c.text_base).grow(1.0).w(0.0).truncate())
        .child(up)
        .child(down)
        .children(into)
        .child(hide);
    if inside {
        line = line.pl(24.0);
    }
    line
}

pub(super) fn folder_line(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    id: &str,
    name: &str,
    stored: &str,
    renaming: bool,
) -> El {
    let picture = if stored.is_empty() { &icons::FOLDER } else { icon_table::by_name(stored) };
    let label = if renaming {
        TextInput::new(&s.shell_dialog_input)
            .label(i18n::display("nav_menu.custom_nav.edit_folder"))
            .width(None)
            .on_edit(slice::dialog_input as fn(&mut State) -> &mut TextEdit)
            .on_submit(|s: &mut State, _tx| commit_name(s))
            .build(k)
            .key(format!("nav-name-{id}"))
            .grow(1.0)
    } else {
        text(name.to_owned())
            .font(k.ty.ui_medium)
            .color(k.c.text_base)
            .grow(1.0)
            .w(0.0)
            .truncate()
    };
    let (rename, current_name) = (id.to_owned(), name.to_owned());
    let edit = tool(
        k,
        format!("nav-rename-{id}"),
        &icons::PENCIL,
        i18n::display("nav_menu.custom_nav.edit_folder"),
        move |s| {
            commit_name(s);
            s.shell_dialog_input = TextEdit::new(current_name.clone());
            slice::edit(s, |sh| {
                if let Some(draft) = sh.nav_draft.as_mut() {
                    draft.renaming = Some(rename.clone());
                }
            });
        },
    );
    let [up, down] = arrows(k, id);
    let folder = id.to_owned();
    let ungroup = tool(
        k,
        format!("nav-ungroup-{id}"),
        &icons::FOLDER_OPEN,
        i18n::display("nav_menu.custom_nav.ungroup_folder"),
        move |s| change(s, |layout| layout.ungroup(&folder)),
    );
    row()
        .key(format!("nav-line-{id}"))
        .w_full()
        .h(34.0)
        
        .gap(4.0)
        .items_center()
        .child(icon_picker(s, k, layer, id, picture, stored, name))
        .child(label)
        .child(edit)
        .child(up)
        .child(down)
        .child(ungroup)
}
