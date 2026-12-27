//! One toast. Like the kit's, but a long title wraps instead of being cut off.

use std::sync::Arc;

use rune::{El, TextStyle, Transition, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, Kit};

use super::icons;
use super::overlay::{Item, Tone};
use crate::state::State;

pub const WIDTH: f32 = 320.0;

pub fn build(item: &Item, k: &Kit) -> El {
    let id = item.id;
    let (glyph, color) = match item.tone {
        Tone::Info => (&icons::INFO, k.c.icon_base),
        Tone::Success => (&icons::CIRCLE_CHECK, k.c.success.icon),
        Tone::Warning => (&icons::TRIANGLE_ALERT, k.c.warning.icon),
        Tone::Error => (&icons::CIRCLE_ALERT, k.c.danger.icon),
    };
    let title = text(item.title.clone())
        .key("title")
        .font(TextStyle { line_height: 20.0, ..k.ty.ui_medium })
        .color(k.c.text_base)
        .wrap()
        .w_full();
    let close = IconButton::new(k.glyph.close)
        .variant(rune_kit::IconButtonVariant::GhostMuted)
        .label(rune::labels::label(rune::Label::Close))
        .on_press(move |s: &mut State| s.ui.toasts.dismiss(id))
        .build(k)
        .key("close")
        .size(20.0, 20.0);
    let top = row()
        .key("top")
        .w_full()
        .gap(12.0)
        .items_start()
        .child(
            el().key("icon")
                .size(16.0, 20.0)
                .center()
                .child(icon(glyph, 16.0).color(color))
                .a11y_hidden(),
        )
        .child(col().key("content").grow(1.0).shrink().min_w(0.0).a11y_hidden().child(title))
        .child(close);
    let mut card = col()
        .key(format!("toast-{id}"))
        .role("status")
        .label(item.title.clone())
        .w(WIDTH)
        .padding(12.0)
        .gap(12.0)
        .radius(8.0)
        .fill(k.c.layer_01);
    card = k.elevate(card, &k.elevation.floating).child(top);
    if let Some(action) = &item.action {
        let act = Arc::clone(&action.act);
        let button = Button::new(action.label.clone())
            .variant(ButtonVariant::Neutral)
            .on_press_tx(move |s: &mut State, tx| {
                s.ui.toasts.dismiss(id);
                act(s, tx);
            })
            .build(k);
        card = card.child(row().key("actions").pl(28.0).child(button));
    }
    card.transition(Transition::move_edge(rune::Edge::Bottom))
        .motion(rune::Spring::new(0.28, 0.0))
}
