//! The overview: its states and the arrangement of its cards.

use rune::{col, El, ScrollSpec, Tx};
use rune_kit::{Button, ButtonVariant, Kit, Spinner};
use vrcx_0_host_desktop::host_capabilities::current_host_capabilities;

use super::{load, parts, people, places, rhythm, time};
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::{self, icons};

/// The game log setting that imports old history.
const IMPORT_SETTING: &str = "advanced.import-recovery.gamelog-import";

pub fn build(s: &State, k: &Kit) -> El {
    let slice = &s.features.activity;
    if !slice.error.is_empty() {
        return ui::empty(
            k,
            &icons::CIRCLE_ALERT,
            &i18n::display("view.activity.error.failed_to_load"),
            &slice.error,
            Some(
                Button::new(i18n::display("common.actions.refresh"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(|s: &mut State| load::reload(s, true))
                    .build(k)
                    .key("activity-retry"),
            ),
        );
    }
    let Some(view) = slice.view.clone() else {
        if slice.loading || !slice.prefs.loaded {
            return spinner(k);
        }
        return no_history(k);
    };
    if view.summary.total_minutes <= 0 {
        if view.coverage.first_source_at.is_empty() {
            return no_history(k);
        }
        return ui::empty(
            k,
            &icons::ACTIVITY,
            &i18n::display("view.activity.empty.window_title"),
            &i18n::t("ui.activity.pick_range", "Pick another range or page back."),
            None,
        );
    }
    // Each with roughly how tall it is while nothing in it is folded open.
    let cards = [
        (330.0, places::worlds(s, k, &view)),
        (470.0, people::companions(s, k, &view)),
        (190.0, rhythm::card(s, k)),
        (150.0, places::access(k, &view)),
        (470.0, people::strangers(s, k, &view)),
        (170.0, places::avatars(s, k)),
    ];
    let cards = cards.into_iter().filter_map(|(tall, card)| Some((tall, card?)));

    let mut body = col().key("activity-overview").w_full().px(crate::ui::edge()).pb(20.0).gap(12.0);
    if view.stale {
        body = body.child(parts::caption(k, i18n::display("view.activity.stale")));
    }
    body = body.child(time::card(k, &view));
    body = body.child(columns(s, cards));
    let since = i18n::moment::written(&view.coverage.first_source_at, |at| i18n::dates::date(at.date_naive()));
    body = body.child(parts::caption(
        k,
        i18n::display_with("view.activity.caveat.recorded_since", &[("date", &since)]),
    ));
    col()
        .key("activity-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(body)
}

/// Cards side by side where there is room, one below another where not.
fn columns(s: &State, cards: impl Iterator<Item = (f32, El)>) -> El {
    let width = crate::shell::page_width(s) - 2.0 * crate::ui::edge();
    let cells = cards.enumerate().map(|(i, (tall, card))| {
        (tall, col().key(format!("activity-cell-{i}")).w_full().pb(16.0).child(card))
    });
    ui::flow::columns(width, 320.0, cells.collect()).key("activity-cards")
}

fn spinner(k: &Kit) -> El {
    rune::el().key("loading").w_full().h_full().center().child(Spinner::new().build(k))
}

/// Nothing was ever recorded: say why, and offer the import.
pub fn no_history(k: &Kit) -> El {
    let ingest = current_host_capabilities().runtime_game_log_ingest;
    let detail = if !ingest.supported {
        i18n::display("view.activity.empty.unsupported")
    } else if !ingest.available {
        i18n::display("view.activity.empty.unavailable")
    } else {
        i18n::display("view.activity.empty.description")
    };
    let action = ingest.supported.then(|| {
        let label = crate::settingsmanifest::entry(IMPORT_SETTING)
            .map(|entry| i18n::display(entry.label_key))
            .unwrap_or_else(|| i18n::t("ui.activity.import", "Import game log"));
        Button::new(label)
            .variant(ButtonVariant::Neutral)
            .on_press_tx(|s: &mut State, tx: &mut Tx| {
                crate::shell::go(s, Route::Settings, tx);
                crate::features::settings::jump(s, IMPORT_SETTING, tx);
            })
            .build(k)
            .key("activity-import")
    });
    ui::empty(k, &icons::ACTIVITY, &i18n::display("view.activity.empty.title"), &detail, action)
}
