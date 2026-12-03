//! Small shared constants the shell reads, ported from the remaining
//! `src/shared/constants/` modules: `pagination.ts`, `feedback.ts`,
//! `dashboard.ts` and `selectableTile.ts`.

/// `VRCHAT_API_DEFAULT_PAGE_SIZE`: the page size VRChat's API defaults to.
pub const VRCHAT_API_DEFAULT_PAGE_SIZE: u32 = 100;

/// `VRCHAT_PROFILE_MAX_PAGES`: the furthest a profile list pages.
pub const VRCHAT_PROFILE_MAX_PAGES: u32 = 50;

/// `FEEDBACK_SUBMIT_COOLDOWN_MS`: how long the feedback form waits between
/// submissions.
pub const FEEDBACK_SUBMIT_COOLDOWN_MS: u64 = 60_000;

/// `DASHBOARD_STORAGE_KEY`.
pub const DASHBOARD_STORAGE_KEY: &str = "VRCX_dashboardConfigs";

/// `DASHBOARD_NAV_KEY_PREFIX`.
pub const DASHBOARD_NAV_KEY_PREFIX: &str = "dashboard-";

/// `DEFAULT_DASHBOARD_ICON`.
pub const DEFAULT_DASHBOARD_ICON: &str = "lucide:LayoutDashboard";

/// `DASHBOARD_BLOCKED_PANEL_KEYS`: the panels a dashboard may not place.
pub const DASHBOARD_BLOCKED_PANEL_KEYS: &[&str] = &["friend-list", "moderation", "tools"];

/// Whether a dashboard may place a panel.
#[must_use]
pub fn is_dashboard_panel_allowed(key: &str) -> bool {
    !DASHBOARD_BLOCKED_PANEL_KEYS.contains(&key)
}

/// `TILE_MOTION`: the press motion, kept as the geometry a renderer needs.
/// `duration-150 ease-[cubic-bezier(0.23,1,0.32,1)]`, `active:scale-[0.97]`.
pub const TILE_MOTION_MS: u32 = 150;

/// The scale a tile presses to.
pub const TILE_PRESS_SCALE: f32 = 0.97;

/// `TILE_LOCKED`: `opacity-70 grayscale-[0.6]`.
pub const TILE_LOCKED_OPACITY: f32 = 0.7;

/// The grayscale a locked tile draws at.
pub const TILE_LOCKED_GRAYSCALE: f32 = 0.6;

/// `TILE_SURFACE`: `bg-muted/40`, and `bg-muted/55` on hover.
pub const TILE_SURFACE_OPACITY: f32 = 0.4;

/// The hover opacity of a tile surface.
pub const TILE_SURFACE_HOVER_OPACITY: f32 = 0.55;

/// `TILE_BUSY_OVERLAY`: `bg-background/55`.
pub const TILE_BUSY_OVERLAY_OPACITY: f32 = 0.55;

/// `TILE_LABEL`: the gradient over the bottom of a tilised item, from
/// `black/85` through `black/45` to transparent.
pub const TILE_LABEL_GRADIENT: [f32; 3] = [0.85, 0.45, 0.0];

/// The pad above the label, `pt-6`.
pub const TILE_LABEL_PADDING_TOP: f32 = 24.0;

/// `TILE_CHECK`'s ring width, `ring-2`.
pub const TILE_CHECK_RING: f32 = 2.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_paging_and_cooldown_values_match_the_source() {
        assert_eq!(VRCHAT_API_DEFAULT_PAGE_SIZE, 100);
        assert_eq!(VRCHAT_PROFILE_MAX_PAGES, 50);
        assert_eq!(FEEDBACK_SUBMIT_COOLDOWN_MS, 60_000);
        assert_eq!(DASHBOARD_STORAGE_KEY, "VRCX_dashboardConfigs");
    }

    #[test]
    fn the_blocked_dashboard_panels_are_exactly_the_three_the_source_names() {
        assert_eq!(DASHBOARD_BLOCKED_PANEL_KEYS.len(), 3);
        for key in DASHBOARD_BLOCKED_PANEL_KEYS {
            assert!(!is_dashboard_panel_allowed(key), "{key}");
        }
        assert!(is_dashboard_panel_allowed("feed"));
        assert!(is_dashboard_panel_allowed(""));
        assert!(DASHBOARD_NAV_KEY_PREFIX.ends_with('-'));
    }

    #[test]
    fn the_tile_metrics_are_the_tailwind_values() {
        assert_eq!(TILE_MOTION_MS, 150);
        assert!((TILE_PRESS_SCALE - 0.97).abs() < f32::EPSILON);
        assert!((TILE_LOCKED_OPACITY - 0.7).abs() < f32::EPSILON);
        assert!((TILE_LOCKED_GRAYSCALE - 0.6).abs() < f32::EPSILON);
        assert!((TILE_SURFACE_OPACITY - 0.4).abs() < f32::EPSILON);
        assert!((TILE_SURFACE_HOVER_OPACITY - 0.55).abs() < f32::EPSILON);
        assert_eq!(TILE_LABEL_PADDING_TOP, 24.0);
        assert_eq!(TILE_CHECK_RING, 2.0);
    }
}

