//! The proxy indicator and the zoom popover, ported from
//! `statusBarProxy.ts`, `ProxySegment.tsx` and `ZoomSegment.tsx`.

use crate::theme::Palette;

/// `ProxyIndicatorTone`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyTone {
    Disabled,
    Direct,
    Enabled,
    Warning,
}

impl ProxyTone {
    /// The tooltip key the hover card shows for this tone.
    #[must_use]
    pub fn tooltip_key(self) -> &'static str {
        match self {
            Self::Disabled => "status_bar.proxy_disabled",
            Self::Direct => "status_bar.proxy_enabled_direct",
            Self::Enabled => "status_bar.proxy_enabled_server",
            Self::Warning => "status_bar.proxy_network_issue",
        }
    }

    /// Whether the toggle draws as active: everything except `disabled`, which
    /// keeps the idle fill.
    #[must_use]
    pub fn is_active(self) -> bool {
        self != Self::Disabled
    }
}

/// The resolved proxy state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyIndicator {
    pub tone: ProxyTone,
    /// The server, trimmed. Empty means the proxy connects directly.
    pub server: String,
    /// The `{proxy}` placeholder for the tooltip, on the `enabled` tone only.
    pub tooltip_value: Option<String>,
}

impl ProxyIndicator {
    /// The tooltip, with `{proxy}` filled in for a configured server.
    #[must_use]
    pub fn tooltip(&self) -> String {
        match self.tooltip_value.as_deref() {
            Some(server) => crate::i18n::translate(self.tone.tooltip_key()).map_or_else(
                || crate::i18n::label(self.tone.tooltip_key()).to_owned(),
                |template| template.replace("{proxy}", server),
            ),
            None => crate::i18n::label(self.tone.tooltip_key()).to_owned(),
        }
    }
}

/// `resolveProxyIndicatorState`: disabled wins, then a network issue, then a
/// proxy with no server (direct), then a configured server. `warning` keeps the
/// active fill but overrides the text colour with the ask-me amber.
#[must_use]
pub fn resolve_proxy_indicator(enabled: bool, server: &str, has_network_issue: bool) -> ProxyIndicator {
    let server = server.trim().to_owned();
    if !enabled {
        return ProxyIndicator {
            tone: ProxyTone::Disabled,
            server,
            tooltip_value: None,
        };
    }
    if has_network_issue {
        return ProxyIndicator {
            tone: ProxyTone::Warning,
            server,
            tooltip_value: None,
        };
    }
    if server.is_empty() {
        return ProxyIndicator {
            tone: ProxyTone::Direct,
            server,
            tooltip_value: None,
        };
    }
    ProxyIndicator {
        tone: ProxyTone::Enabled,
        tooltip_value: Some(server.clone()),
        server,
    }
}

/// The trigger's text colour: the warning tone takes the ask-me amber, the rest
/// follow the toggle's own active/idle rule.
#[must_use]
pub fn proxy_text_colour(p: &Palette, tone: ProxyTone) -> rune::Color {
    match tone {
        ProxyTone::Warning => p.theme.knob,
        ProxyTone::Disabled => p.theme.text_secondary,
        ProxyTone::Direct | ProxyTone::Enabled => p.theme.text,
    }
}

/// `formatZoomPercentage`: the level through the normaliser, then `%`.
#[must_use]
pub fn format_zoom_percentage(level: i64) -> String {
    format!("{}%", crate::themes::clamp_zoom(level))
}

/// The zoom popover's three controls: `outline icon` steppers at `size-10` and
/// a reset button between them. `minus` and `plus` are disabled at the bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoomControls {
    pub level: u32,
    pub can_zoom_out: bool,
    pub can_zoom_in: bool,
}

impl ZoomControls {
    /// The controls for a stored level, normalised first.
    #[must_use]
    pub fn new(level: i64) -> Self {
        let level = crate::themes::clamp_zoom(level);
        Self {
            level,
            can_zoom_out: level > crate::themes::MIN_ZOOM_LEVEL,
            can_zoom_in: level < crate::themes::MAX_ZOOM_LEVEL,
        }
    }

    /// `stepQueuedZoomLevelPreference(-ZOOM_STEP)`, clamped at the floor.
    #[must_use]
    pub fn zoom_out(self) -> Self {
        Self::new(i64::from(self.level) - i64::from(crate::themes::ZOOM_STEP))
    }

    /// `stepQueuedZoomLevelPreference(ZOOM_STEP)`, clamped at the ceiling.
    #[must_use]
    pub fn zoom_in(self) -> Self {
        Self::new(i64::from(self.level) + i64::from(crate::themes::ZOOM_STEP))
    }

    /// `queueZoomLevelPreference(DEFAULT_ZOOM_LEVEL)`.
    #[must_use]
    pub fn reset(self) -> Self {
        Self::new(i64::from(crate::themes::DEFAULT_ZOOM_LEVEL))
    }

    /// The label the trigger and the reset button show.
    #[must_use]
    pub fn label(self) -> String {
        format_zoom_percentage(i64::from(self.level))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_proxy_tone_order_is_disabled_then_warning_then_direct_then_enabled() {
        // Disabled beats everything, even a network issue.
        let disabled = resolve_proxy_indicator(false, "127.0.0.1:8080", true);
        assert_eq!(disabled.tone, ProxyTone::Disabled);
        assert_eq!(disabled.server, "127.0.0.1:8080");
        assert!(disabled.tooltip_value.is_none());

        let warning = resolve_proxy_indicator(true, "127.0.0.1:8080", true);
        assert_eq!(warning.tone, ProxyTone::Warning);
        assert!(warning.tooltip_value.is_none());

        // Enabled with no server is a direct connection, not an error.
        let direct = resolve_proxy_indicator(true, "   ", false);
        assert_eq!(direct.tone, ProxyTone::Direct);
        assert_eq!(direct.server, "");

        let enabled = resolve_proxy_indicator(true, " 127.0.0.1:8080 ", false);
        assert_eq!(enabled.tone, ProxyTone::Enabled);
        assert_eq!(enabled.server, "127.0.0.1:8080");
        assert_eq!(enabled.tooltip_value.as_deref(), Some("127.0.0.1:8080"));
    }

    #[test]
    fn only_a_configured_server_fills_the_tooltip_placeholder() {
        assert!(resolve_proxy_indicator(true, "", false)
            .tooltip()
            .contains("direct"));
        let configured = resolve_proxy_indicator(true, "host:1", false).tooltip();
        assert!(configured.contains("host:1"), "{configured}");
    }

    #[test]
    fn the_toggle_is_active_for_every_tone_but_disabled() {
        assert!(!ProxyTone::Disabled.is_active());
        for tone in [ProxyTone::Direct, ProxyTone::Enabled, ProxyTone::Warning] {
            assert!(tone.is_active(), "{tone:?}");
        }
    }

    #[test]
    fn the_zoom_label_is_the_normalised_level() {
        assert_eq!(format_zoom_percentage(100), "100%");
        assert_eq!(format_zoom_percentage(0), "50%");
        assert_eq!(format_zoom_percentage(1000), "200%");
        assert_eq!(format_zoom_percentage(-5), "50%");
    }

    #[test]
    fn the_steppers_stop_at_the_bounds_and_the_reset_returns_to_the_default() {
        let middle = ZoomControls::new(100);
        assert!(middle.can_zoom_in && middle.can_zoom_out);
        assert_eq!(middle.zoom_in().level, 105);
        assert_eq!(middle.zoom_out().level, 95);

        let floor = ZoomControls::new(50);
        assert!(!floor.can_zoom_out);
        assert_eq!(floor.zoom_out().level, 50);

        let ceiling = ZoomControls::new(200);
        assert!(!ceiling.can_zoom_in);
        assert_eq!(ceiling.zoom_in().level, 200);

        // A level outside the range normalises before the bounds are read.
        let clamped_high = ZoomControls::new(9999);
        assert_eq!(clamped_high.level, 200);
        assert!(!clamped_high.can_zoom_in);

        assert_eq!(ceiling.reset().level, 100);
        assert_eq!(ceiling.reset().label(), "100%");
    }
}

