//! Theme tokens: Rune's palette wrapped so the shell has one place to change.

use rune::tok::{self, Theme};

/// The subset of tokens the shell uses, resolved for the current scheme.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub theme: Theme,
    pub accent: rune::Color,
}

/// Resolves the palette for `dark`.
#[must_use]
pub fn palette(dark: bool) -> Palette {
    Palette {
        theme: tok::theme(dark),
        // 0 is Rune's blue accent, the closest match to the app's default.
        accent: tok::accent(0, dark),
    }
}

/// Resolves the palette including the user's theme colour. Rune has a fixed
/// accent set, so the key picks the nearest one; `default` stays neutral.
#[must_use]
pub fn palette_for(dark: bool, theme_color: &str) -> Palette {
    // `tok::accent` cycles six hues in this order: blue(256), violet(300),
    // red(357), yellow(58), green(152), neutral(265). Map each theme colour to
    // the closest one, and keep `default` neutral.
    let index = match theme_color {
        "blue" => 0,
        "violet" => 1,
        "red" | "rose" => 2,
        "yellow" | "orange" => 3,
        "green" => 4,
        _ => 5,
    };
    Palette {
        theme: tok::theme(dark),
        accent: tok::accent(index, dark),
    }
}

/// Sidebar width when expanded, matching the web layout.
pub const NAV_WIDTH: f32 = 232.0;
/// Sidebar width when collapsed.
pub const NAV_WIDTH_COLLAPSED: f32 = 60.0;
/// Height of the title bar strip; `AppTitleBar` declares `h-8`.
pub const TITLEBAR_HEIGHT: f32 = 32.0;
/// Height of the footer strip; `AppStatusBar` declares `h-7`.
pub const FOOTER_HEIGHT: f32 = 28.0;

/// The table metrics `globals.css` declares, in the default and the
/// `is-compact-table` sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableMetrics {
    /// `--vrcx-0-table-header-height`.
    pub header_height: f32,
    /// `--vrcx-0-table-row-height`.
    pub row_height: f32,
    /// `--vrcx-0-table-cell-padding-inline`.
    pub cell_padding_inline: f32,
    /// `--vrcx-0-table-cell-padding-block`.
    pub cell_padding_block: f32,
    /// `--vrcx-0-table-control-cell-padding-block`.
    pub control_padding_block: f32,
}

/// The default table metrics: a 2rem header, 2.5rem rows, 12px inline padding.
pub const TABLE_METRICS: TableMetrics = TableMetrics {
    header_height: 32.0,
    row_height: 40.0,
    cell_padding_inline: 12.0,
    cell_padding_block: 8.0,
    control_padding_block: 4.0,
};

/// The `:root.is-compact-table` metrics: a 1.75rem header, 2rem rows.
pub const COMPACT_TABLE_METRICS: TableMetrics = TableMetrics {
    header_height: 28.0,
    row_height: 32.0,
    cell_padding_inline: 8.0,
    cell_padding_block: 4.0,
    control_padding_block: 0.0,
};

impl TableMetrics {
    /// The metrics a compact table draws with, or the default ones.
    #[must_use]
    pub fn of(compact: bool) -> Self {
        if compact {
            COMPACT_TABLE_METRICS
        } else {
            TABLE_METRICS
        }
    }
}
/// The scrolling table viewport's height: the rows scroll under a pinned pager
/// so the bar stays in reach at the smallest supported window.
pub const TABLE_VIEWPORT_HEIGHT: f32 = 496.0;

/// Padding inside the content pane.
pub const CONTENT_PADDING: f32 = 20.0;
/// Height of one sidebar row.
pub const NAV_ROW_HEIGHT: f32 = 32.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_colour_maps_to_a_distinct_accent() {
        let blue = palette_for(true, "blue").accent;
        let violet = palette_for(true, "violet").accent;
        let red = palette_for(true, "red").accent;
        let yellow = palette_for(true, "yellow").accent;
        let green = palette_for(true, "green").accent;
        let neutral = palette_for(true, "default").accent;
        let all = [blue, violet, red, yellow, green, neutral];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a, b, "two theme colours share an accent");
            }
        }
        // Rose shares red's hue and orange shares yellow's.
        assert_eq!(palette_for(true, "rose").accent, red);
        assert_eq!(palette_for(true, "orange").accent, yellow);
        // An unknown key falls back to neutral, never panics.
        assert_eq!(palette_for(true, "nonsense").accent, neutral);
    }

    #[test]
    fn the_light_and_dark_accents_differ() {
        assert_ne!(
            palette_for(true, "blue").accent,
            palette_for(false, "blue").accent
        );
    }

    #[test]
    fn layout_constants_match_the_web_shell() {
        assert_eq!(NAV_WIDTH, 232.0);
        assert_eq!(NAV_WIDTH_COLLAPSED, 60.0);
        assert_eq!(TITLEBAR_HEIGHT, 32.0);
        assert_eq!(FOOTER_HEIGHT, 28.0);
        assert_eq!(NAV_ROW_HEIGHT, 32.0);
    }
}
