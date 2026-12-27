//! The choices of what is sent with pictures.

use std::sync::Arc;
use rune::{El, col, row, text};
use rune_kit::{Checkbox, Kit, Select, Switch};
use vrcx_0_core::screenshots::{
    ScreenshotShareCompression, ScreenshotShareFields};
use crate::i18n::display;
use crate::state::State;

pub type Change = Arc<dyn Fn(&mut State, &dyn Fn(&mut ScreenshotShareFields))>;
type Set = fn(&mut ScreenshotShareFields, bool);

fn switch_row(
    k: &Kit,
    key: &'static str,
    title: &str,
    hint: Option<&str>,
    on: bool,
    change: &Change,
    set: Set,
) -> El {
    let change = Arc::clone(change);
    let mut words = col().grow(1.0).min_w(0.0).child(
        text(title.to_owned()).font(k.ty.ui).color(k.c.text_base),
    );
    if let Some(hint) = hint {
        words = words.child(text(hint.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap());
    }
    row().key(key).w_full().gap(12.0).items_center().child(words).child(
        Switch::new(on)
            .label(title.to_owned())
            .hide_label()
            .on_toggle_tx(move |s: &mut State, _| change(s, &|fields| set(fields, !on)))
            .build(k),
    )
}

/// The choices of what goes with the pictures, shared by both dialogs.
pub fn options(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    prefix: &'static str,
    value: ScreenshotShareFields,
    change: Change,
) -> Vec<El> {
    let info: [(&str, bool, Set); 5] = [
        ("world", value.world, |f, on| f.world = on),
        ("time", value.time, |f, on| f.time = on),
        ("player_count", value.player_count, |f, on| f.player_count = on),
        ("people", value.people, |f, on| f.people = on),
        ("stay", value.stay, |f, on| f.stay = on),
    ];
    let mut checks = Vec::new();
    for (name, on, set) in info {
        let change = Arc::clone(&change);
        checks.push(
            Checkbox::new(on)
                .label(display(&format!("view.tools.screenshot_share.fields.{name}")))
                .on_toggle_tx(move |s: &mut State, _| change(s, &|fields| set(fields, !on)))
                .build(k)
                .key(format!("{prefix}-{name}")),
        );
    }

    let qualities = [
        ScreenshotShareCompression::High,
        ScreenshotShareCompression::Standard,
        ScreenshotShareCompression::Original,
    ];
    let names = ["high", "standard", "original"];
    let labels: Vec<String> = names
        .iter()
        .map(|name| display(&format!("view.tools.screenshot_share.compression.{name}")))
        .collect();
    let at = qualities.iter().position(|each| *each == value.compression).unwrap_or(0);
    let id = if prefix == "send" { "share-quality-send" } else { "share-quality-draft" };
    let title = display("view.tools.screenshot_share.compression.title");
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let choose = Arc::clone(&change);
    let chosen = labels.clone();
    let select = Select::new(id, &refs)
        .match_trigger_width()
        .menu_min_width(crate::ui::kit::menu_width(&refs))
        .appearance(rune_kit::SelectAppearance::Field)
        .label(title.clone())
        .width(200.0)
        .current(Some(refs[at]))
        .open(s.ui.is_open(id))
        .on_toggle(move |s: &mut State| s.ui.toggle(id))
        .on_close(|s: &mut State| s.ui.open = None)
        .on_choose(move |s: &mut State, picked: &str, _| {
            s.ui.open = None;
            if let Some(at) = chosen.iter().position(|label| label == picked) {
                choose(s, &|fields| fields.compression = qualities[at]);
            }
        })
        .build(k, layer);
    let hint = display(&format!("view.tools.screenshot_share.compression.{}_hint", names[at]));

    let mut out = vec![
        text(display("view.tools.screenshot_share.fields.title"))
            .font(k.ty.small_medium)
            .color(k.c.text_faint),
        crate::ui::ticks(checks),
        text(title).font(k.ty.small_medium).color(k.c.text_faint),
        select,
        text(hint).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap(),
        switch_row(
            k,
            "share-print",
            &display("view.tools.screenshot_share.print"),
            Some(&display("view.tools.screenshot_share.print_hint")),
            value.print,
            &change,
            |f, on| f.print = on,
        ),
        switch_row(
            k,
            "share-spoiler",
            &display("view.tools.screenshot_share.spoiler"),
            None,
            value.spoiler,
            &change,
            |f, on| f.spoiler = on,
        ),
    ];
    if value.compression == ScreenshotShareCompression::Original {
        out.push(switch_row(
            k,
            "share-metadata",
            &display("view.tools.screenshot_share.metadata"),
            Some(&display("view.tools.screenshot_share.metadata_hint")),
            value.metadata,
            &change,
            |f, on| f.metadata = on,
        ));
    }
    out
}

