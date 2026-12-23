//! The page: which dashboard, its toolbar, and the states without one.

use rune::{El, TextEdit, Tx, col, el, row, spacer};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, TextInput};

use super::storage;
use crate::i18n;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::{self, icons};

pub fn actions(s: &State, k: &Kit, _layer: &mut Vec<El>, route: Route) -> Vec<El> {
    let slice = &s.features.dashboard;
    if route != Route::Dashboard || !s.signed_in || slice.draft.is_some() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if super::shown(s).is_some() {
        out.push(
            Button::new(i18n::display("dashboard.actions.start_editing"))
                .variant(ButtonVariant::GhostMuted)
                .icon(&icons::PENCIL)
                .on_press(storage::edit)
                .build(k)
                .key("dashboard-edit"),
        );
    }
    if !slice.boards.is_empty() {
        out.push(new_button(k));
    }
    out
}

fn new_button(k: &Kit) -> El {
    Button::new(i18n::display("dashboard.new_dashboard"))
        .icon(&icons::PLUS)
        .on_press_tx(storage::create)
        .build(k)
        .key("dashboard-new")
}

pub fn page(s: &State, k: &Kit, layer: &mut Vec<El>, route: Route) -> Option<El> {
    if route != Route::Dashboard {
        return None;
    }
    let slice = &s.features.dashboard;
    if slice.boards.is_empty() {
        let waiting = match &slice.load {
            Load::Idle => Some(Load::Loading),
            Load::Ready => None,
            other => Some(other.clone()),
        };
        if let Some(state) = waiting {
            let retry = |s: &mut State, tx: &mut Tx| storage::load(s, tx);
            return ui::loading(k, &state, retry).map(|content| ui::page("dashboard", None, content));
        }
        let content = ui::empty(
            k,
            &icons::LAYOUT_DASHBOARD,
            &i18n::display("view.dashboard.empty.no_dashboard_definitions_are_stored_yet"),
            "",
            Some(new_button(k)),
        );
        return Some(ui::page("dashboard", None, content));
    }
    let Some(board) = super::shown(s) else {
        return Some(ui::page("dashboard", Some(bar(s, k)), missing(k)));
    };
    let content = if slice.draft.is_some() {
        super::editor::editor(s, k, layer)
    } else {
        super::grid::grid(s, k, layer, board)
    };
    Some(ui::page("dashboard", Some(bar(s, k)), content))
}

fn missing(k: &Kit) -> El {
    let buttons = row()
        .gap(8.0)
        .child(
            Button::new(i18n::display("view.dashboard.action.open_first_dashboard"))
                .variant(ButtonVariant::Contrast)
                .on_press_tx(|s: &mut State, tx| {
                    let first = s.features.dashboard.boards.first().map(|b| b.id.clone());
                    if let Some(first) = first {
                        super::select(s, &first, tx);
                    }
                })
                .build(k),
        )
        .child(
            Button::new(i18n::display("view.dashboard.action.back_to_feed"))
                .on_press_tx(|s: &mut State, tx| crate::shell::go(s, Route::Feed, tx))
                .build(k),
        );
    ui::empty(
        k,
        &icons::LAYOUT_DASHBOARD,
        &i18n::display("view.dashboard.empty.that_dashboard_no_longer_exists_in_the_stored_config"),
        "",
        Some(buttons),
    )
}

/// The dashboards to choose from, or the draft's name and what to do with it.
fn bar(s: &State, k: &Kit) -> El {
    let slice = &s.features.dashboard;
    if let Some(draft) = &slice.draft {
        return edit_bar(s, k, draft);
    }
    ui::filter_bar(slice.boards.iter().map(|board| {
        let id = board.id.clone();
        ui::chip(
            k,
            &format!("dashboard-tab-{}", board.id),
            &board.name,
            board.id == slice.current,
            move |s: &mut State, tx| super::select(s, &id, tx),
        )
    }))
    .flex_wrap()
}

fn edit_bar(s: &State, k: &Kit, draft: &storage::Draft) -> El {
    let slice = &s.features.dashboard;
    let at = slice.boards.iter().position(|b| b.id == slice.current).unwrap_or(0);
    let name = TextInput::new(&draft.name)
        .label(i18n::display("view.dashboard.label.dashboard_name"))
        .placeholder(i18n::display("view.dashboard.label.dashboard_name"))
        .width(Some(200.0))
        .on_edit(|s: &mut State| -> &mut TextEdit {
            // The field exists only while there is a draft.
            &mut s.features.dashboard.draft.get_or_insert_default().name
        })
        .on_submit(|s: &mut State, tx| storage::save(s, tx))
        .build(k)
        .key("dashboard-name");
    let mover = |key: &str, picture, label: String, by: isize, off: bool| {
        IconButton::new(picture)
            .variant(IconButtonVariant::GhostMuted)
            .label(label.clone())
            .help(label)
            .disabled(off)
            .on_press(move |s: &mut State| storage::reorder(s, by))
            .build(k)
            .key(key.to_owned())
    };
    let delete = Button::new(i18n::display("common.actions.delete"))
        .variant(ButtonVariant::Danger)
        .icon(&icons::TRASH2)
        .on_press(ask_delete)
        .build(k)
        .key("dashboard-delete");
    let cancel = Button::new(i18n::display("common.actions.cancel"))
        .variant(ButtonVariant::Ghost)
        .on_press_tx(storage::cancel)
        .build(k)
        .key("dashboard-cancel");
    let save = Button::new(i18n::display("common.actions.save"))
        .variant(ButtonVariant::Contrast)
        .disabled(!storage::dirty(s))
        .on_press_tx(storage::save)
        .build(k)
        .key("dashboard-save");
    let left = i18n::t("ui.dashboard.move_left", "Move dashboard left");
    let right = i18n::t("ui.dashboard.move_right", "Move dashboard right");
    ui::filter_bar([
        name,
        mover("dashboard-left", &icons::CHEVRON_LEFT, left, -1, at == 0),
        mover("dashboard-right", &icons::CHEVRON_RIGHT, right, 1, at + 1 >= slice.boards.len()),
        col().child(el()).child(spacer()).grow(1.0),
        delete,
        cancel,
        save,
    ])
    .flex_wrap()
}

fn ask_delete(s: &mut State) {
    let id = s.features.dashboard.current.clone();
    s.ui.confirm = Some(
        ui::Confirm::new(
            i18n::display("view.dashboard.modal.delete_dashboard"),
            i18n::display("view.dashboard.modal.this_removes_the_dashboard_definition_from_the_s"),
            i18n::display("common.actions.delete"),
            move |s: &mut State, tx| storage::delete(s, &id, tx),
        )
        .danger(),
    );
}
