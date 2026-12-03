//! Known-size virtual rows, ported 1:1 from `src/lib/knownSizeVirtualRows.ts`.
//!
//! The table views position every row by accumulating its height, then ask for
//! the window that overlaps the viewport plus an overscan.

/// A row with a known height.
#[derive(Debug, Clone, PartialEq)]
pub struct Row<T> {
    pub item: T,
    /// Height in logical pixels; negative values clamp to zero.
    pub height: f32,
    /// Distance from the top of the list.
    pub top: f32,
}

/// A list of positioned rows and its total height.
#[derive(Debug, Clone, PartialEq)]
pub struct Positioned<T> {
    pub rows: Vec<Row<T>>,
    pub total_height: f32,
}

/// `positionKnownSizeRows`: lays the rows out from the top, clamping heights.
#[must_use]
pub fn position_rows<T: Clone>(rows: &[(T, f32)]) -> Positioned<T> {
    let mut top = 0.0_f32;
    let mut positioned = Vec::with_capacity(rows.len());
    for (item, height) in rows {
        let height = height.max(0.0);
        positioned.push(Row {
            item: item.clone(),
            height,
            top,
        });
        top += height;
    }
    Positioned {
        rows: positioned,
        total_height: top,
    }
}

/// Arguments of `getVisibleKnownSizeRows`.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub scroll_top: f32,
    pub viewport_height: f32,
    pub overscan: f32,
}

/// `getVisibleKnownSizeRows`: rows overlapping `scroll_top..scroll_top+viewport`
/// widened by `overscan` on both sides.
#[must_use]
pub fn visible_rows<T: Clone>(rows: &[Row<T>], window: Window) -> Vec<Row<T>> {
    if rows.is_empty() {
        return Vec::new();
    }
    let scroll_top = window.scroll_top.max(0.0);
    let viewport_height = window.viewport_height.max(0.0);
    let overscan = window.overscan.max(0.0);
    let start = (scroll_top - overscan).max(0.0);
    let end = scroll_top + viewport_height + overscan;
    rows.iter()
        .filter(|row| {
            let top = row.top.max(0.0);
            let height = row.height.max(0.0);
            top + height >= start && top <= end
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(heights: &[f32]) -> Positioned<u32> {
        let items: Vec<(u32, f32)> = heights
            .iter()
            .enumerate()
            .map(|(index, height)| (index as u32, *height))
            .collect();
        position_rows(&items)
    }

    #[test]
    fn rows_are_stacked_from_the_top() {
        let p = rows(&[10.0, 20.0, 5.0]);
        assert_eq!(p.total_height, 35.0);
        assert_eq!(p.rows[0].top, 0.0);
        assert_eq!(p.rows[1].top, 10.0);
        assert_eq!(p.rows[2].top, 30.0);
        assert_eq!(p.rows[2].height, 5.0);
    }

    #[test]
    fn negative_heights_clamp_to_zero() {
        let p = rows(&[-5.0, 10.0]);
        assert_eq!(p.rows[0].height, 0.0);
        assert_eq!(p.rows[1].top, 0.0);
        assert_eq!(p.total_height, 10.0);
    }

    #[test]
    fn an_empty_list_positions_to_nothing() {
        let p = position_rows::<u32>(&[]);
        assert!(p.rows.is_empty());
        assert_eq!(p.total_height, 0.0);
        assert!(visible_rows(&p.rows, Window { scroll_top: 0.0, viewport_height: 100.0, overscan: 0.0 }).is_empty());
    }

    #[test]
    fn the_viewport_selects_overlapping_rows() {
        let p = rows(&[10.0; 10]); // 0..100
        let visible = visible_rows(&p.rows, Window { scroll_top: 25.0, viewport_height: 30.0, overscan: 0.0 });
        let tops: Vec<f32> = visible.iter().map(|r| r.top).collect();
        // 20..30 overlaps, 30..60 overlaps, 60..70 touches at 60? no: top 60 > end 55 so excluded.
        assert_eq!(tops, vec![20.0, 30.0, 40.0, 50.0]);
    }

    #[test]
    fn overscan_widens_the_window_on_both_sides() {
        let p = rows(&[10.0; 10]);
        let visible = visible_rows(&p.rows, Window { scroll_top: 50.0, viewport_height: 10.0, overscan: 15.0 });
        let tops: Vec<f32> = visible.iter().map(|r| r.top).collect();
        assert_eq!(tops, vec![30.0, 40.0, 50.0, 60.0, 70.0]);
    }

    #[test]
    fn negative_window_values_clamp() {
        let p = rows(&[10.0; 3]);
        let visible = visible_rows(&p.rows, Window { scroll_top: -100.0, viewport_height: -5.0, overscan: -1.0 });
        // start 0, end 0: only the row starting at 0 (and any zero-height row there) qualifies.
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].top, 0.0);
    }

    #[test]
    fn scrolling_past_the_end_selects_nothing() {
        let p = rows(&[10.0; 3]);
        let visible = visible_rows(&p.rows, Window { scroll_top: 500.0, viewport_height: 100.0, overscan: 0.0 });
        assert!(visible.is_empty());
    }
}
