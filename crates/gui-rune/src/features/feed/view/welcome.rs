//! The first-run tip: a new feed offers to bring history over.

use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Kit};

use super::super::prefs;
use crate::features::settings;
use crate::state::{Route, State};
use crate::ui::icons;
use crate::{i18n, shell};

/// Opens the settings page on one of its import rows.
fn to_setting(s: &mut State, id: &'static str, tx: &mut Tx) {
    shell::go(s, Route::Settings, tx);
    settings::jump(s, id, tx);
}

fn dismiss(s: &mut State) {
    s.features.feed.welcome = false;
    s.features.feed.prefs.welcome_seen = true;
    prefs::write(s, "onboarding_welcome_seen", "true".to_owned());
}

/// What the tip says, and the import rows it leads to. Game logs can only be
/// imported where the app can read them.
fn offers(game_logs: bool) -> (&'static str, Vec<(&'static str, &'static str, &'static str)>) {
    let mut rows = vec![(
        "feed-welcome-import",
        "view.settings.advanced.advanced_ui.import_recovery.import_from_vrcx",
        "advanced.import-recovery.import-from-vrcx",
    )];
    if !game_logs {
        return ("view.feed.first_run_tip.description_without_logs", rows);
    }
    rows.push((
        "feed-welcome-game-log",
        "view.settings.advanced.advanced_ui.import_recovery.game_log.label",
        "advanced.import-recovery.gamelog-import",
    ));
    ("view.feed.first_run_tip.description", rows)
}

pub fn build(s: &State, k: &Kit) -> El {
    let (description, rows) = offers(s.features.feed.game_log_import);
    let buttons = rows.into_iter().map(|(key, label, id)| {
        Button::new(i18n::display(label))
            .variant(ButtonVariant::Neutral)
            .icon(&icons::DOWNLOAD)
            .on_press_tx(move |s: &mut State, tx| to_setting(s, id, tx))
            .build(k)
            .key(key)
    });
    col()
        .key("feed-welcome")
        .mx(20.0)
        .mb(12.0)
        .padding(12.0)
        .gap(6.0)
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .child(
            text(i18n::display("view.feed.first_run_tip.title"))
                .font(k.ty.ui_medium)
                .color(k.c.text_base),
        )
        .child(text(i18n::display(description)).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap())
        .child(
            row().gap(8.0).pt(4.0).wrap().children(buttons).child(
                Button::new(i18n::display("view.feed.first_run_tip.dismiss"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(dismiss)
                    .build(k)
                    .key("feed-welcome-dismiss"),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_logs_are_offered_only_where_they_can_be_read() {
        let (words, rows) = offers(false);
        assert_eq!((words, rows.len()), ("view.feed.first_run_tip.description_without_logs", 1));
        let (words, rows) = offers(true);
        assert_eq!((words, rows.len()), ("view.feed.first_run_tip.description", 2));
    }
}
