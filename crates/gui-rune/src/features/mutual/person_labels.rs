//! Which names to write on one person's graph, so that they stay readable.

use std::cmp::Reverse;

use super::canvas::shorten;
use super::model::Scene;

/// The height of a written name, in points on screen.
const HEIGHT: f32 = 14.0;
/// Room left beside a name, so two in a row do not read as one.
const GAP: f32 = 6.0;

/// The box a name takes under its dot, as left, top, right and bottom in
/// points on screen. The width is a generous guess at 11 pt.
pub(super) fn area(scene: &Scene, at: &[[f32; 2]], scale: f32, i: usize) -> [f32; 4] {
    let name = shorten(&scene.graph.nodes[i].label);
    let width: f32 = name.chars().map(|c| if c.is_ascii() { 6.2 } else { 11.0 }).sum();
    let (x, top) = (at[i][0] * scale, (at[i][1] + scene.radius[i] + 1.0) * scale);
    let half = (width + GAP) / 2.0;
    [x - half, top, x + half, top + HEIGHT]
}

fn covers(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The best connected first, leaving out a name that would cover one already
/// written. While the pointer is on somebody, only they and their neighbours
/// are lit, and all of those are written. The person in the middle is linked to
/// everyone, so resting on them lights everyone and changes nothing.
pub(super) fn written(
    scene: &Scene,
    at: &[[f32; 2]],
    scale: f32,
    hovered: Option<usize>,
) -> Vec<usize> {
    if let Some(focus) = hovered.filter(|&i| i > 0) {
        let mut lit = vec![focus];
        lit.extend(scene.neighbors[focus].iter().copied());
        return lit;
    }
    let mut order: Vec<usize> = (0..scene.graph.nodes.len()).collect();
    order.sort_by_key(|&i| (Reverse(scene.neighbors[i].len()), i));
    let mut taken: Vec<[f32; 4]> = Vec::new();
    order.retain(|&i| {
        let area = area(scene, at, scale, i);
        let free = !taken.iter().any(|other| covers(other, &area));
        if free {
            taken.push(area);
        }
        free
    });
    order
}
