//! The status bar's session toggles and their hover cards, ported from
//! `DoNotDisturbMenu.tsx`, `BackgroundModeButton.tsx`, `statusBarToggle.ts` and
//! `StatusBarHoverCard.tsx`.
//!
//! The mode arithmetic and the labels are pure; the command that sets the mode
//! belongs to the runtime, so the caller passes the resulting snapshot in.

use crate::theme::Palette;
use rune::tok::{radius, space, type_};
use rune::{El, col, row, text};

/// `StatusBarToggleSize`: the toggle is `size-6` with no radius, because the
/// status bar has no rounded corners.
pub const TOGGLE_SIZE: f32 = 24.0;

/// `STATUS_BAR_TOGGLE_ACTIVE`'s fill: the selected surface.
#[must_use]
pub fn toggle_fill(p: &Palette, active: bool) -> rune::Color {
    if active { p.accent } else { rune::Color::TRANSPARENT }
}

/// `STATUS_BAR_TOGGLE_IDLE`'s text colour.
#[must_use]
pub fn toggle_text(p: &Palette, active: bool) -> rune::Color {
    if active { p.theme.text } else { p.theme.text_secondary }
}

/// `NotificationDoNotDisturbMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoNotDisturbMode {
    Off,
    OneHour,
    ThreeHours,
    UntilStopped,
}

impl DoNotDisturbMode {
    /// The mode's wire value.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::OneHour => "oneHour",
            Self::ThreeHours => "threeHours",
            Self::UntilStopped => "untilStopped",
        }
    }

    /// The mode a wire value names.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::Off,
            Self::OneHour,
            Self::ThreeHours,
            Self::UntilStopped,
        ]
        .into_iter()
        .find(|mode| mode.wire() == value)
    }

    /// Whether the mode silences notifications: everything but `off`.
    #[must_use]
    pub fn is_active(self) -> bool {
        self != Self::Off
    }

    /// The menu entry's label key.
    #[must_use]
    pub fn label_key(self) -> &'static str {
        match self {
            Self::OneHour => "status_bar.do_not_disturb_one_hour",
            Self::ThreeHours => "status_bar.do_not_disturb_three_hours",
            Self::UntilStopped => "status_bar.do_not_disturb_until_stopped",
            Self::Off => "status_bar.do_not_disturb_turn_off",
        }
    }
}

/// The active session (cast to a local time string by the caller) and mode.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DoNotDisturb {
    pub mode: Option<DoNotDisturbMode>,
    /// `endsAt`, an ISO timestamp, for the timed modes only.
    pub ends_at: Option<String>,
}

impl DoNotDisturb {
    /// The current mode, `off` when the snapshot has none.
    #[must_use]
    pub fn mode(&self) -> DoNotDisturbMode {
        self.mode.unwrap_or(DoNotDisturbMode::Off)
    }

    /// Whether notifications are currently silenced.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.mode().is_active()
    }

    /// The hover card's state line: `off`, `on`, or the end time for a timed
    /// mode. `untilStopped` never shows a time even if one is recorded.
    #[must_use]
    pub fn state_label(&self, end_time: Option<&str>) -> String {
        let mode = self.mode();
        if !mode.is_active() {
            return crate::i18n::label("status_bar.card.off").to_owned();
        }
        match (mode, self.ends_at.as_deref(), end_time) {
            (DoNotDisturbMode::UntilStopped, _, _) | (_, None, _) | (_, _, None) => {
                crate::i18n::label("status_bar.card.on").to_owned()
            }
            (_, Some(_), Some(time)) => crate::i18n::translate("status_bar.do_not_disturb_until")
                .map_or_else(
                    || crate::i18n::label("status_bar.card.on").to_owned(),
                    |template| template.replace("{time}", time),
                ),
        }
    }

    /// The trigger's tooltip: the plain label when off, the active label when
    /// on, and the "until" line for a timed mode.
    #[must_use]
    pub fn tooltip(&self, end_time: Option<&str>) -> String {
        let mode = self.mode();
        if !mode.is_active() {
            return crate::i18n::label("status_bar.do_not_disturb").to_owned();
        }
        if mode == DoNotDisturbMode::UntilStopped || self.ends_at.is_none() || end_time.is_none() {
            return crate::i18n::label("status_bar.do_not_disturb_active").to_owned();
        }
        self.state_label(end_time)
    }

    /// The menu's entries in order, each with whether it is the current one and
    /// whether the "turn off" item is offered — that item only exists while a
    /// mode is active, after a separator.
    #[must_use]
    pub fn menu_entries(&self) -> Vec<(DoNotDisturbMode, bool)> {
        let current = self.mode();
        let mut entries: Vec<(DoNotDisturbMode, bool)> = [
            DoNotDisturbMode::OneHour,
            DoNotDisturbMode::ThreeHours,
            DoNotDisturbMode::UntilStopped,
        ]
        .into_iter()
        .map(|mode| (mode, mode == current))
        .collect();
        if current.is_active() {
            entries.push((DoNotDisturbMode::Off, false));
        }
        entries
    }
}

/// `StatusBarHoverCard`: a `w-72` card at the segment's end, `gap-2`, `text-xs`
/// — the icon and title on one line with the state at the far end, the
/// description under them, the caller's children, then the click hints below a
/// hairline.
#[must_use]
pub fn hover_card(
    p: &Palette,
    key: &str,
    title: &str,
    state: Option<&str>,
    description: Option<&str>,
    click_hint: Option<&str>,
    right_click_hint: Option<&str>,
) -> El {
    let mut head = row()
        .key(format!("{key}-head"))
        .w_full()
        .items_center()
        .gap(space::S2)
        .child(
            text(crate::i18n::label(title).to_owned())
                .key(format!("{key}-title"))
                .font(rune::TextStyle::new(14.0, 500.0))
                .color(p.theme.text),
        );
    if let Some(state) = state {
        head = head.child(
            text(state.to_owned())
                .key(format!("{key}-state"))
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    let mut card = col()
        .key(key)
        .w(288.0)
        .gap(space::S2)
        .padding(space::S3)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(head);
    if let Some(description) = description.filter(|value| !value.is_empty()) {
        card = card.child(
            text(crate::i18n::label(description).to_owned())
                .key(format!("{key}-description"))
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    let mut hints = col()
        .key(format!("{key}-hints"))
        .w_full()
        .gap(space::S1)
        .pt(space::S2)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.theme.separator);
    let mut any_hint = false;
    for (label, hint) in [
        ("status_bar.card.click", click_hint),
        ("status_bar.card.right_click", right_click_hint),
    ] {
        if let Some(hint) = hint {
            any_hint = true;
            hints = hints.child(
                row()
                    .key(format!("{key}-hint-{}", crate::i18n::label(label)))
                    .items_center()
                    .gap(space::S2)
                    .child(crate::widgets::kbd(
                        p,
                        &format!("{key}-kbd-{}", crate::i18n::label(label)),
                        crate::i18n::label(label),
                    ))
                    .child(
                        text(hint.to_owned())
                            .font(type_::LABEL)
                            .color(p.theme.text_secondary),
                    ),
            );
        }
    }
    if any_hint {
        card = card.child(hints);
    }
    card
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mode_round_trips_and_only_off_is_inactive() {
        for mode in [
            DoNotDisturbMode::Off,
            DoNotDisturbMode::OneHour,
            DoNotDisturbMode::ThreeHours,
            DoNotDisturbMode::UntilStopped,
        ] {
            assert_eq!(DoNotDisturbMode::parse(mode.wire()), Some(mode));
            assert_eq!(mode.is_active(), mode != DoNotDisturbMode::Off);
        }
        assert_eq!(DoNotDisturbMode::parse(""), None);
        assert_eq!(DoNotDisturbMode::parse("onehour"), None);
    }

    #[test]
    fn an_empty_snapshot_reads_as_off() {
        let idle = DoNotDisturb::default();
        assert_eq!(idle.mode(), DoNotDisturbMode::Off);
        assert_eq!(idle.state_label(None), "Off");
        assert_eq!(idle.tooltip(None), crate::i18n::label("status_bar.do_not_disturb"));
        assert_eq!(idle.menu_entries().len(), 3);
    }

    #[test]
    fn a_timed_mode_shows_its_end_time_but_until_stopped_never_does() {
        let timed = DoNotDisturb {
            mode: Some(DoNotDisturbMode::OneHour),
            ends_at: Some("2024-01-01T10:30:00Z".to_owned()),
        };
        assert!(timed.is_active());
        assert_eq!(timed.state_label(Some("10:30")), "Until 10:30");
        // Without a resolved time the card falls back to plain "on".
        assert_eq!(timed.state_label(None), "On");
        assert_eq!(timed.menu_entries().len(), 4);
        assert_eq!(timed.menu_entries()[3].0, DoNotDisturbMode::Off);

        let until_stopped = DoNotDisturb {
            mode: Some(DoNotDisturbMode::UntilStopped),
            ends_at: Some("2024-01-01T10:30:00Z".to_owned()),
        };
        assert_eq!(until_stopped.state_label(Some("10:30")), "On");
        assert_eq!(
            until_stopped.tooltip(Some("10:30")),
            crate::i18n::label("status_bar.do_not_disturb_active")
        );
    }

    #[test]
    fn the_menu_marks_the_current_mode_and_offers_turn_off_only_while_active() {
        let active = DoNotDisturb {
            mode: Some(DoNotDisturbMode::ThreeHours),
            ends_at: None,
        };
        let entries = active.menu_entries();
        assert!(entries[1].1, "three hours is current");
        assert!(!entries[0].1);
        assert!(!entries[3].1, "turn off is never a checkbox");
        let inactive = DoNotDisturb::default().menu_entries();
        assert!(inactive.iter().all(|(_, checked)| !checked));
    }

    #[test]
    fn the_toggle_fill_and_text_follow_the_active_state() {
        let p = crate::theme::palette(true);
        assert_eq!(toggle_fill(&p, false), rune::Color::TRANSPARENT);
        assert_eq!(toggle_fill(&p, true), p.accent);
        assert_eq!(toggle_text(&p, false), p.theme.text_secondary);
        assert_eq!(toggle_text(&p, true), p.theme.text);
        assert_eq!(TOGGLE_SIZE, 24.0);
    }
}

