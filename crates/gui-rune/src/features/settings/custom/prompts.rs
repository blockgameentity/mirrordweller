//! Questions whose second button is more than "Cancel".

use rune::{El, row, spacer};
use rune_kit::{Button, ButtonVariant, Dialog, Kit};

use super::{Open, maintenance, media};
use crate::i18n;
use crate::state::State;

fn answer(
    k: &Kit,
    key: &str,
    label: &str,
    variant: ButtonVariant,
    then: impl Fn(&mut State) + 'static,
) -> El {
    Button::new(i18n::display(label))
        .variant(variant)
        .on_press(move |s: &mut State| {
            s.features.settings.custom.open = Open::None;
            then(s);
        })
        .build(k)
        .key(key.to_owned())
}

fn ask(key: &str, title: &str, detail: &str, buttons: [El; 2]) -> Dialog {
    Dialog::new(key.to_owned(), i18n::display(title))
        .open(true)
        .description(i18n::display(detail))
        .width(440.0)
        .fit()
        .child(row().w_full().px(16.0).pb(16.0).gap(8.0).child(spacer()).children(buttons))
}

/// Offered when cropping is switched on: crop what was saved before, or skip.
pub fn crop(k: &Kit, layer: &mut Vec<El>) {
    let buttons = [
        answer(k, "crop-skip", "view.settings.modal.skip", ButtonVariant::Neutral, |_| {}),
        answer(
            k,
            "crop-all",
            "view.settings.modal.crop_prints",
            ButtonVariant::Contrast,
            media::crop_existing,
        ),
    ];
    ask(
        "settings-crop-prints",
        "view.settings.modal.crop_existing_prints",
        "view.settings.modal.crop_already_saved_instance_prints_in_the_config",
        buttons,
    )
    .on_close(|s: &mut State| s.features.settings.custom.open = Open::None)
    .build(k, layer);
}

/// VRCX still has its database open. It cannot be dismissed, only answered:
/// look again once VRCX is closed, or import anyway.
pub fn vrcx_running(k: &Kit, layer: &mut Vec<El>) {
    let buttons = [
        answer(
            k,
            "vrcx-again",
            "message.database.legacy_vrcx_check_again",
            ButtonVariant::Neutral,
            |s| maintenance::migrate(s, false),
        ),
        answer(
            k,
            "vrcx-force",
            "message.database.legacy_vrcx_force_migration",
            ButtonVariant::Danger,
            |s| maintenance::migrate(s, true),
        ),
    ];
    ask(
        "settings-vrcx-running",
        "message.database.legacy_vrcx_running_title",
        "message.database.legacy_vrcx_running_description",
        buttons,
    )
    .build(k, layer);
}
