//! The shadcn form and message primitives: `Alert`, `Label` and the `Field`
//! parts, split from [`crate::widgets`] so each file stays inside the cap.

use rune::tok::{radius, space};
use rune::{El, TextStyle, el, row, text};

use crate::theme::Palette;

/// `SelectionActionBar`: the floating pill the selection UIs use —
/// `absolute inset-x-0 bottom-3`, a centred `rounded-full border bg-popover
/// px-3 py-1.5 shadow-lg` row holding a status, the select-all button, the
/// caller's actions and a round clear button.
#[must_use]
pub fn selection_action_bar(
    p: &Palette,
    key: &str,
    status: &str,
    select_all: El,
    actions: Vec<El>,
) -> El {
    let mut bar = row()
        .key(format!("{key}-pill"))
        .w_fit()
        .max_w(720.0)
        .items_center()
        .gap(6.0)
        .px(crate::widgets::space::S3)
        .py(6.0)
        .radius(9999.0)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(
            text(status.to_owned())
                .key(format!("{key}-status"))
                .font(TextStyle::new(14.0, 500.0))
                .color(p.theme.text_secondary),
        )
        .child(select_all);
    for action in actions {
        bar = bar.child(action);
    }
    bar.child(
        crate::widgets::button(
            p,
            &format!("{key}-clear"),
            "common.actions.clear",
            crate::widgets::ButtonVariant::Ghost,
            crate::widgets::ButtonSize::IconXs,
        )
        .radius(9999.0),
    )
}

/// `Alert`'s variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertVariant {
    Default,
    Destructive,
}

/// `Alert`: `grid gap-0.5 rounded-lg border px-2.5 py-2 text-sm`, a title over
/// its description.
#[must_use]
pub fn alert(
    p: &Palette,
    key: &str,
    variant: AlertVariant,
    title: &str,
    description: &str,
) -> El {
    let (colour, border) = match variant {
        AlertVariant::Default => (p.theme.text, p.theme.card_border),
        AlertVariant::Destructive => (p.theme.text, p.theme.separator),
    };
    let mut body = rune::col()
        .key(format!("{key}-body"))
        .w_full()
        .gap(2.0)
        .child(
            text(title.to_owned())
                .key(format!("{key}-title"))
                .font(TextStyle::new(14.0, 500.0))
                .color(colour),
        );
    if !description.is_empty() {
        body = body.child(
            text(description.to_owned())
                .key(format!("{key}-description"))
                .font(TextStyle::new(14.0, 400.0))
                .color(p.theme.text_secondary),
        );
    }
    el()
        .key(key)
        .role("alert")
        .w_full()
        .px(10.0)
        .py(space::S2)
        .radius(radius::LG)
        .fill(p.theme.card)
        .border(1.0, border)
        .child(body)
}

/// `Label`: `inline-flex items-center gap-2 text-sm font-medium`, the caption a
/// field or a setting row puts above its control.
#[must_use]
pub fn label(p: &Palette, key: &str, label: &str) -> El {
    row()
        .key(key)
        .w_fit()
        .items_center()
        .gap(space::S2)
        .child(
            text(label.to_owned())
                .font(TextStyle::new(14.0, 500.0))
                .color(p.theme.text),
        )
}

/// `FieldDescription`: `text-sm leading-normal text-muted-foreground`, the hint
/// under a control.
#[must_use]
pub fn field_description(p: &Palette, key: &str, description: &str) -> El {
    text(description.to_owned())
        .key(key)
        .font(TextStyle::new(14.0, 400.0))
        .color(p.theme.text_secondary)
}

/// `FieldError`: `text-destructive text-sm font-normal`, `role="alert"`.
#[must_use]
pub fn field_error(p: &Palette, key: &str, message: &str) -> El {
    text(message.to_owned())
        .key(key)
        .role("alert")
        .font(TextStyle::new(14.0, 400.0))
        .color(p.theme.text)
}

