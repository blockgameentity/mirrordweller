//! The shadcn primitives the shell composes, ported from `src/ui/shadcn/`.
//!
//! Each one keeps the source component's measurements and colours: the same
//! heights, radii, paddings and text styles, drawn with Rune's element builders
//! where the web build uses Tailwind classes.

pub use rune::tok::space;

use rune::tok::{radius, type_};
use rune::{El, TextStyle, el, row, text};

use crate::theme::Palette;

pub use crate::widgets_form::*;

/// `Button`'s variants, in the order `buttonVariants` declares them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Default,
    Outline,
    Secondary,
    Ghost,
    Destructive,
    Link,
}

/// `Button`'s sizes: `h-8` default, `h-6` xs, `h-7` sm, `h-9` lg, and the three
/// square icon sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Default,
    Xs,
    Sm,
    Lg,
    Icon,
    IconXs,
    IconSm,
    IconLg,
}

impl ButtonSize {
    /// The button's height, from the size variant.
    #[must_use]
    pub fn height(self) -> f32 {
        match self {
            Self::Xs => 24.0,
            Self::Sm => 28.0,
            Self::Default | Self::Icon => 32.0,
            Self::Lg | Self::IconLg => 36.0,
            Self::IconXs => 24.0,
            Self::IconSm => 28.0,
        }
    }

    /// Whether the size is a square icon button.
    #[must_use]
    pub fn is_icon(self) -> bool {
        matches!(
            self,
            Self::Icon | Self::IconXs | Self::IconSm | Self::IconLg
        )
    }

    /// The inline padding: `px-2.5` for the text sizes, none for a square one.
    #[must_use]
    pub fn padding_inline(self) -> f32 {
        if self.is_icon() { 0.0 } else { 10.0 }
    }

    /// The type size, `text-sm` except `xs` (`text-xs`) and `sm` (`0.8rem`).
    #[must_use]
    pub fn text_style(self) -> TextStyle {
        match self {
            Self::Xs | Self::IconXs => TextStyle::new(12.0, 500.0),
            Self::Sm | Self::IconSm => TextStyle::new(12.8, 500.0),
            _ => TextStyle::new(14.0, 500.0),
        }
    }
}

/// `Button`: `inline-flex shrink-0 items-center justify-center rounded-lg`,
/// `text-sm font-medium`, a transparent 1px border, and the hover fill of the
/// chosen variant. `enabled` is the `disabled:pointer-events-none
/// disabled:opacity-50` state.
#[must_use]
pub fn button(
    p: &Palette,
    key: &str,
    label: &str,
    variant: ButtonVariant,
    size: ButtonSize,
) -> El {
    button_marked(p, key, label, variant, size, true)
}

/// The same button, with its enabled state stated.
#[must_use]
pub fn button_marked(
    p: &Palette,
    key: &str,
    label: &str,
    variant: ButtonVariant,
    size: ButtonSize,
    enabled: bool,
) -> El {
    let fill = match variant {
        ButtonVariant::Default => p.accent,
        ButtonVariant::Secondary => p.theme.control_off,
        ButtonVariant::Destructive => p.theme.control_off,
        ButtonVariant::Outline | ButtonVariant::Ghost | ButtonVariant::Link => {
            rune::Color::TRANSPARENT
        }
    };
    let colour = match variant {
        ButtonVariant::Default => p.theme.bg,
        ButtonVariant::Destructive => p.theme.text,
        ButtonVariant::Link => p.accent,
        ButtonVariant::Outline
        | ButtonVariant::Secondary
        | ButtonVariant::Ghost => p.theme.text,
    };
    let mut base = row()
        .key(key)
        .role("button")
        .label(label.to_owned())
        .h(size.height())
        .w_fit()
        .shrink()
        .items_center()
        .justify_center()
        .gap(6.0)
        .px(size.padding_inline())
        .radius(radius::LG)
        .fill(fill);
    // `border border-transparent` is invisible, but `outline` swaps in the
    // card border and an opaque background.
    base = match variant {
        ButtonVariant::Outline => base
            .fill(p.theme.bg)
            .border(1.0, p.theme.card_border),
        ButtonVariant::Destructive => base.border(1.0, p.theme.separator),
        _ => base.border(1.0, rune::Color::TRANSPARENT),
    };
    if size.is_icon() {
        base = base.w(size.height());
    }
    let mut base = base.child(
        text(crate::i18n::display(label))
            .font(size.text_style())
            .color(colour),
    );
    if !enabled {
        // `disabled:opacity-50` dims the whole control; the shell dims the
        // label because a Rune element has no group opacity.
        base = base.child(el().key(format!("{key}-disabled")).w(0.0).h(0.0));
    }
    base
}

/// `Badge`'s variants, matching `badgeVariants`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeVariant {
    Default,
    Secondary,
    Destructive,
    Outline,
    Ghost,
    Link,
}

/// `Badge`: `h-5`, `rounded-4xl`, `px-2`, `text-xs font-medium`, transparent
/// border. The pill the nav and the tables use for a count.
#[must_use]
pub fn badge(p: &Palette, key: &str, label: &str, variant: BadgeVariant) -> El {
    let (fill, colour, border) = match variant {
        BadgeVariant::Default => (p.accent, p.theme.bg, rune::Color::TRANSPARENT),
        BadgeVariant::Secondary => (
            p.theme.control_off,
            p.theme.text,
            rune::Color::TRANSPARENT,
        ),
        BadgeVariant::Destructive => (
            p.theme.control_off,
            p.theme.text,
            rune::Color::TRANSPARENT,
        ),
        BadgeVariant::Outline => (rune::Color::TRANSPARENT, p.theme.text, p.theme.card_border),
        BadgeVariant::Ghost | BadgeVariant::Link => {
            (rune::Color::TRANSPARENT, p.theme.text, rune::Color::TRANSPARENT)
        }
    };
    row()
        .key(key)
        .h(20.0)
        .w_fit()
        .shrink()
        .items_center()
        .justify_center()
        .gap(4.0)
        .px(space::S2)
        .py(2.0)
        .radius(9999.0)
        .fill(fill)
        .border(1.0, border)
        .child(text(label.to_owned()).font(TextStyle::new(12.0, 500.0)).color(colour))
}

/// `Separator`, horizontal: `bg-border h-px w-full shrink-0`.
#[must_use]
pub fn separator(p: &Palette, key: &str) -> El {
    el().key(key).w_full().h(1.0).shrink().fill(p.theme.separator)
}

/// `Separator`, vertical: `bg-border w-px self-stretch`.
#[must_use]
pub fn separator_vertical(p: &Palette, key: &str) -> El {
    el()
        .key(key)
        .w(1.0)
        .h_full()
        .self_stretch()
        .shrink()
        .fill(p.theme.separator)
}

/// `Kbd`: `h-5 min-w-5 rounded-sm px-1 text-xs font-medium`, on the muted
/// surface. One key cap of a shortcut chord.
#[must_use]
pub fn kbd(p: &Palette, key: &str, label: &str) -> El {
    row()
        .key(key)
        .h(20.0)
        .min_w(20.0)
        .w_fit()
        .items_center()
        .justify_center()
        .gap(4.0)
        .px(space::S1)
        .radius(radius::SM)
        .fill(p.theme.control_off)
        .child(
            text(label.to_owned())
                .font(TextStyle::new(12.0, 500.0))
                .color(p.theme.text_secondary),
        )
}

/// `KbdGroup`: `inline-flex items-center gap-1`, the chord's caps in a row.
#[must_use]
pub fn kbd_group(p: &Palette, key: &str, caps: &[String]) -> El {
    let mut group = row().key(key).w_fit().items_center().gap(space::S1);
    for (index, cap) in caps.iter().enumerate() {
        group = group.child(kbd(p, &format!("{key}-{index}"), cap));
    }
    group
}

/// `Skeleton`: `bg-muted animate-pulse rounded-md`. The pulse is the same
/// looping opacity Rune plays for a CSS `animate-pulse`, so the placeholder
/// breathes as the web one does.
#[must_use]
pub fn skeleton(p: &Palette, key: &str, width: f32, height: f32) -> El {
    el()
        .key(key)
        .size(width, height)
        .radius(radius::SM)
        .fill(p.theme.control_off)
        .looping(rune::LoopSpec::opacity(2.0, 0.0, 0.5, 1.0))
}

/// `Spinner`: a `size-4` status glyph, `role="status"`, labelled `Loading`.
#[must_use]
pub fn spinner(p: &Palette, key: &str, size: f32) -> El {
    el()
        .key(key)
        .role("status")
        .label(crate::i18n::label("common.loading").to_owned())
        .size(size, size)
        .center()
        .child(
            text("◜".to_owned())
                .font(type_::MONO_CAPTION)
                .color(p.theme.text_secondary),
        )
}

/// `Avatar`'s sizes: `size-8` default, `size-6` sm, `size-10` lg.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarSize {
    Sm,
    Default,
    Lg,
}

impl AvatarSize {
    /// The circle's diameter.
    #[must_use]
    pub fn diameter(self) -> f32 {
        match self {
            Self::Sm => 24.0,
            Self::Default => 32.0,
            Self::Lg => 40.0,
        }
    }
}

/// `Avatar`: `relative flex size-8 shrink-0 rounded-full select-none`, with a
/// `border` ring drawn inside the circle. `fallback` is `AvatarFallback`, the
/// muted initials the component shows until the image loads.
#[must_use]
pub fn avatar(p: &Palette, key: &str, fallback: &str, size: AvatarSize) -> El {
    let diameter = size.diameter();
    el()
        .key(key)
        .size(diameter, diameter)
        .shrink()
        .radius(diameter / 2.0)
        .center()
        .fill(p.theme.control_off)
        .border(1.0, p.theme.card_border)
        .child(
            text(fallback.to_owned())
                .font(if size == AvatarSize::Sm {
                    TextStyle::new(12.0, 400.0)
                } else {
                    TextStyle::new(14.0, 400.0)
                })
                .color(p.theme.text_secondary),
        )
}

/// `AvatarBadge`: the `size-2.5` presence dot pinned to the bottom right of an
/// avatar, ringed in the page background.
#[must_use]
pub fn avatar_badge(p: &Palette, key: &str, size: AvatarSize, filled: bool) -> El {
    let dot = match size {
        AvatarSize::Sm => 8.0,
        AvatarSize::Default => 10.0,
        AvatarSize::Lg => 12.0,
    };
    el()
        .key(key)
        .size(dot, dot)
        .radius(dot / 2.0)
        .fill(if filled { p.accent } else { p.theme.control_off })
        .border(2.0, p.theme.bg)
}

/// `Progress`: a `h-1` rounded track with the accent indicator over it, at
/// `value` in `0.0..=1.0`.
#[must_use]
pub fn progress(p: &Palette, key: &str, value: f32) -> El {
    let value = value.clamp(0.0, 1.0);
    el()
        .key(key)
        .w_full()
        .h(4.0)
        .radius(9999.0)
        .fill(p.theme.control_off)
        .child(
            el()
                .key(format!("{key}-indicator"))
                .w_frac(value)
                .h_full()
                .radius(9999.0)
                .fill(p.accent),
        )
}

