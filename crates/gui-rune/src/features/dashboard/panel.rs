//! What fills one panel.

use rune::{El, Icon, col, icon, row, spacer, text};
use rune_kit::Kit;
use serde_json::Value;

use super::{Address, embed, names, widget};
use crate::dashboard::{definition, resolve_panel_key};
use crate::i18n;
use crate::state::{Route, State};
use crate::ui::{self, icons};

/// The card every panel sits in.
#[must_use]
pub fn card(k: &Kit, address: Address) -> El {
    col()
        .key(format!("dashboard-panel-{}-{}", address.0, address.1))
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .clip_rounded(8.0)
}

fn placeholder(k: &Kit, address: Address, picture: Option<&'static Icon>, words: String) -> El {
    card(k, address).border_dash(4.0, 4.0).center().px(12.0).child(
        row()
            .gap(6.0)
            .items_center()
            .children(picture.map(|it| icon(it, 14.0).color(k.c.icon_muted)))
            .child(text(words).font(k.ty.ui).color(k.c.text_muted)),
    )
}

/// The line over a panel: what it is, which leads to its page, and what can be done with it.
#[must_use]
pub fn head(
    k: &Kit,
    key: String,
    picture: &'static Icon,
    title: String,
    count: usize,
    route: Route,
    trailing: impl IntoIterator<Item = El>,
) -> El {
    let link = row()
        .key(key)
        .role("link")
        .label(title.clone())
        .h(24.0)
        .px(6.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| crate::shell::go(s, route, tx))
        .child(icon(picture, 14.0).color(k.c.icon_muted))
        .child(text(title).font(k.ty.ui_medium).color(k.c.text_base))
        .children((count > 0).then(|| text(i18n::number(count)).font(k.ty.small).color(k.c.text_faint)))
        .child(icon(&icons::CHEVRON_RIGHT, 12.0).color(k.c.icon_faint));
    row()
        .w_full()
        .h(32.0)
        .px(4.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], k.c.border_muted)
        .child(link)
        .child(spacer())
        .children(trailing)
}

pub fn panel(s: &State, k: &Kit, layer: &mut Vec<El>, value: &Value, address: Address) -> El {
    let editing = s.features.dashboard.draft.is_some();
    let Some(key) = resolve_panel_key(Some(value)).filter(|key| !key.is_empty()) else {
        return if editing {
            let words = i18n::display("view.dashboard.action.select_panel");
            placeholder(k, address, Some(&icons::PLUS), words)
        } else {
            placeholder(k, address, None, i18n::display("view.dashboard.label.panel_not_configured"))
        };
    };
    let Some(found) = definition(Some(&key)) else {
        let words = i18n::display("view.dashboard.error.unsupported_panel");
        return placeholder(k, address, None, format!("{words} {key}"));
    };
    if found.category == "widget" {
        return card(k, address).child(widget::widget(s, k, value, address));
    }
    let Some(route) = embed::route_of(&key) else {
        return placeholder(k, address, None, names::name(found));
    };
    // Its page fits the panel, not the window.
    let room = super::panel_width(s, address) - 2.0;
    let page = ui::measure::inside(Some(room), || embed::page(s, k, layer, route));
    // As under the tabs of its own page, where this one brings the space itself.
    let above = if route == Route::FriendLocations { 0.0 } else { 10.0 };
    let at = format!("dashboard-open-{}-{}", address.0, address.1);
    card(k, address)
        .child(head(k, at, names::glyph(found), names::name(found), 0, route, None))
        .child(page.w_full().grow(1.0).min_h(0.0).mt(above))
}
