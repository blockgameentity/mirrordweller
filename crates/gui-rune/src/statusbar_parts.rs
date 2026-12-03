//! `StatusDot` and `StatusSegment`, ported from
//! `src/components/layout/status-bar/StatusBarParts.tsx`.
//!
//! A segment is a `h-6` row: a `size-2` status dot, a `text-xs` tertiary label
//! and an optional `text-xs` secondary value, `gap-1.5`, `px-2`. A segment with
//! an action is the `ghost sm` button at `rounded-none`, so it keeps the same
//! height and loses only the corner radius.

use rune::{El, TextStyle, el, row, text};

use crate::theme::Palette;

/// The status a dot reports: `active` is the online green, `warn` the active
/// amber, and a major alert the busy red.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DotState {
    Idle,
    Active,
    Warn,
    Danger,
}

/// `ALERT_BLINK`: the opacity a warning dot dips to, and its cycle count.
pub const ALERT_BLINK_OPACITY: f32 = 0.15;
/// `ALERT_BLINK.halfCycles`.
pub const ALERT_BLINK_HALF_CYCLES: u32 = 6;
/// `ALERT_BLINK.halfCycleMs`.
pub const ALERT_BLINK_HALF_CYCLE_MS: u64 = 600;

impl DotState {
    /// The dot's fill, matching the `bg-*` class the component picks.
    #[must_use]
    pub fn colour(self, p: &Palette) -> rune::Color {
        match self {
            Self::Idle => p.theme.control_off,
            Self::Active => p.accent,
            Self::Warn => p.theme.knob,
            Self::Danger => p.theme.indicator,
        }
    }

    /// Whether the dot blinks: only a warning or a major alert does.
    #[must_use]
    pub fn alerts(self) -> bool {
        matches!(self, Self::Warn | Self::Danger)
    }
}

/// `StatusDot`: `inline-block size-2 shrink-0 rounded-full`. A warning or a
/// major alert dims to `ALERT_BLINK_OPACITY` and back for
/// `ALERT_BLINK_HALF_CYCLES` half cycles, which is `dimBlink`'s pulse.
#[must_use]
pub fn status_dot(p: &Palette, key: &str, state: DotState) -> El {
    let mut dot = el()
        .key(key)
        .size(8.0, 8.0)
        .shrink()
        .radius(4.0)
        .fill(state.colour(p));
    if state.alerts() {
        // The half cycle is 600ms, so the full period is twice that, played
        // `ALERT_BLINK_HALF_CYCLES` times and then left at full opacity.
        let period = (ALERT_BLINK_HALF_CYCLE_MS * 2) as f64 / 1000.0;
        dot = dot
            .looping(rune::LoopSpec::opacity(
                period,
                0.0,
                ALERT_BLINK_OPACITY,
                1.0,
            ))
            .loop_times(ALERT_BLINK_HALF_CYCLES);
    }
    dot
}

/// A segment's content: what every variant shares.
struct Parts<'a> {
    key: &'a str,
    label: &'a str,
    value: Option<&'a str>,
    state: Option<DotState>,
}

/// `StatusSegment` without an action: `flex h-6 min-w-0 shrink-0 items-center
/// gap-1.5 px-2`.
fn segment(p: &Palette, parts: Parts<'_>) -> El {
    let mut base = row()
        .key(format!("status-{}", parts.key))
        .h(24.0)
        .min_w(0.0)
        .shrink()
        .items_center()
        .gap(6.0)
        .px(8.0);
    if let Some(state) = parts.state {
        base = base.child(status_dot(p, &format!("status-{}-dot", parts.key), state));
    }
    base = base.child(
        text(crate::i18n::display(parts.label))
            .key(format!("status-{}-label", parts.key))
            .font(TextStyle::new(12.0, 400.0))
            .color(p.theme.text_secondary),
    );
    if let Some(value) = parts.value.filter(|value| !value.is_empty()) {
        base = base.child(
            text(value.to_owned())
                .key(format!("status-{}-value", parts.key))
                .font(TextStyle::new(12.0, 400.0))
                .color(p.theme.text),
        );
    }
    base
}

/// A static segment with a dot and a value.
#[must_use]
pub fn segment_with_dot(
    p: &Palette,
    key: &str,
    label: &str,
    value: &str,
    state: DotState,
) -> El {
    segment(
        p,
        Parts {
            key,
            label,
            value: Some(value),
            state: Some(state),
        },
    )
}

/// A static segment with no dot and no value: the clock, zoom and uptime chips.
#[must_use]
pub fn segment_label(p: &Palette, key: &str, value: &str) -> El {
    segment(
        p,
        Parts {
            key,
            label: value,
            value: None,
            state: None,
        },
    )
}

/// A segment with an action: the `ghost sm` button, `rounded-none`, which is
/// what the servers and realtime segments are so they can be clicked.
#[must_use]
pub fn segment_button(
    p: &Palette,
    key: &str,
    label: &str,
    value: &str,
    state: DotState,
    on_press: fn(&mut crate::State),
) -> El {
    segment(p, Parts {
        key,
        label,
        value: Some(value),
        state: Some(state),
    })
    .role("button")
    .label(crate::i18n::display(label))
    .focusable(true)
    .on_press(on_press)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_alerts_blink_and_they_blink_as_the_source_says() {
        assert!(!DotState::Idle.alerts());
        assert!(!DotState::Active.alerts());
        assert!(DotState::Warn.alerts());
        assert!(DotState::Danger.alerts());
        assert_eq!(ALERT_BLINK_OPACITY, 0.15);
        assert_eq!(ALERT_BLINK_HALF_CYCLES, 6);
        assert_eq!(ALERT_BLINK_HALF_CYCLE_MS, 600);
    }
}

