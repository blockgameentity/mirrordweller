//! What fills one panel.

use rune::{El, col, el, text};
use rune_kit::{Button, ButtonVariant, Kit};
use serde_json::Value;

use super::{Address, embed, widget};
use crate::dashboard::{definition, resolve_panel_key};
use crate::i18n;
use crate::state::{Route, State};

/// The card every panel sits in.
#[must_use]
pub fn card(k: &Kit, address: Address) -> El {
    col()
        .key(format!("dashboard-panel-{}-{}", address.0, address.1))
        .radius(8.0)
        .fill(k.c.surface_raised)
        .border(1.0, k.c.border_muted)
        .clip_rounded(8.0)
}

fn placeholder(k: &Kit, address: Address, words: String) -> El {
    card(k, address).border_dash(4.0, 4.0).center().px(12.0).child(
        text(words).font(k.ty.ui).color(k.c.text_muted),
    )
}

pub fn panel(s: &State, k: &Kit, layer: &mut Vec<El>, value: &Value, address: Address) -> El {
    let Some(key) = resolve_panel_key(Some(value)).filter(|key| !key.is_empty()) else {
        return placeholder(k, address, i18n::display("view.dashboard.label.panel_not_configured"));
    };
    let Some(found) = definition(Some(&key)) else {
        let words = i18n::display("view.dashboard.error.unsupported_panel");
        return placeholder(k, address, format!("{words} {key}"));
    };
    if found.category == "widget" {
        return card(k, address).child(widget::widget(s, k, value, address));
    }
    if let Some(route) = embed::route_of(&key) {
        return card(k, address)
            .pt(10.0)
            .child(embed::page(s, k, layer, route).w_full().grow(1.0).min_h(0.0));
    }
    // A page that cannot be shown inside a panel gets a way to it.
    let open = Button::new(i18n::display("common.actions.open"))
        .variant(ButtonVariant::Outline)
        .on_press_tx(|s: &mut State, tx| crate::shell::go(s, Route::FavoriteGroups, tx))
        .build(k)
        .key("dashboard-panel-open");
    card(k, address).center().gap(8.0).child(el()).child(
        col()
            .items_center()
            .gap(8.0)
            .child(text(i18n::display(found.label_key)).font(k.ty.ui_medium).color(k.c.text_base))
            .child(
                text(i18n::display("view.dashboard.label.route_available"))
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            )
            .child(open),
    )
}
