//! What the page says when it has nothing to list.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Kit, Spinner};

use super::super::control;
use super::super::prefs::View;
use crate::state::{Route, State};
use crate::store::Load;
use crate::ui::icons;
use crate::{i18n, shell, ui};

fn to_setting(s: &mut State, id: &'static str, tx: &mut Tx) {
    shell::go(s, Route::Settings, tx);
    crate::features::settings::jump(s, id, tx);
}

fn button(
    k: &Kit,
    key: &str,
    label: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(i18n::display(label))
        .variant(ButtonVariant::Neutral)
        .on_press_tx(press)
        .build(k)
        .key(key.to_owned())
}

/// The page body in place of the list, or `None` when there are rows.
pub fn build(s: &State, k: &Kit) -> Option<El> {
    let slice = &s.features.sessions;
    let sessions_view = slice.prefs.view == View::Sessions;
    let failed = i18n::display("view.game_log.error.game_log_failed_to_load");
    if s.store.me().is_empty() {
        let text =
            i18n::display("view.game_log.empty.no_authenticated_user_is_available_for_the_game_log_snapshot");
        return Some(ui::empty(k, &icons::USER, &text, "", None));
    }
    if control::waits_for_favorites(s) {
        let title = i18n::display("view.game_log.description.favorites_are_still_hydrating");
        return Some(match &s.store.favorites.load {
            Load::Failed(error) => ui::empty(k, &icons::CIRCLE_ALERT, &failed, error, None),
            _ => ui::empty(k, &icons::STAR, &title, "", Some(Spinner::new().build(k))),
        });
    }
    let empty = if sessions_view { slice.sessions.is_empty() } else { slice.rows.is_empty() };
    if !empty {
        return None;
    }
    match &slice.data {
        Load::Ready => {}
        Load::Failed(error) => {
            let retry = button(k, "sessions-retry", "common.action.retry", |s, _| {
                control::reload(s);
            });
            return Some(ui::empty(k, &icons::CIRCLE_ALERT, &failed, error, Some(retry)));
        }
        Load::Idle | Load::Loading => return ui::loading(k, &Load::Loading, |_, _| {}),
    }
    if control::is_filtered(s) {
        let (title, detail) = if sessions_view {
            (
                "view.game_log.empty.no_game_log_sessions_match_the_current_filters",
                "view.game_log.description.broaden_the_filters_or_search_query_to_see_more_recent_sessions",
            )
        } else {
            (
                "view.game_log.empty.no_game_log_rows_match_the_current_filters",
                "view.game_log.description.broaden_the_filters_or_search_query_to_see_more_results",
            )
        };
        let clear = button(k, "sessions-clear", "empty_state.clear_search_and_filters", |s, _| {
            control::clear_filters(s);
        });
        return Some(ui::empty(
            k,
            &icons::SEARCH,
            &i18n::display(title),
            &i18n::display(detail),
            Some(clear),
        ));
    }
    let import = || {
        button(
            k,
            "sessions-import",
            "view.settings.advanced.advanced_ui.import_recovery.game_log.label",
            |s, tx| to_setting(s, "advanced.import-recovery.gamelog-import", tx),
        )
    };
    let prefs = &slice.prefs;
    let (detail, action) = if !prefs.supported {
        ("empty_state.game_log_unsupported_description", None)
    } else if prefs.disabled {
        let enable = button(k, "sessions-enable", "empty_state.game_log_enable_action", |s, tx| {
            to_setting(s, "advanced.storage.gamelog", tx);
        });
        ("empty_state.game_log_disabled_description", Some(enable))
    } else if !prefs.available {
        ("empty_state.game_log_unavailable_description", Some(import()))
    } else {
        ("empty_state.game_log_description", Some(import()))
    };
    Some(ui::empty(
        k,
        &icons::HISTORY,
        &i18n::display("empty_state.game_log_title"),
        &i18n::display(detail),
        action,
    ))
}
