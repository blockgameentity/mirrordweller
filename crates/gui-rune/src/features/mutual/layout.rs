//! Force-directed placement in the manner of ForceAtlas2, with a Barnes-Hut
//! tree for the repulsion, then a pass that pulls overlapping circles apart.
//! It runs off the UI thread.

use super::tree::Tree;

pub const ITERATIONS: (f32, f32) = (300.0, 1500.0);
pub const SPACING: (f32, f32) = (8.0, 240.0);

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub iterations: f32,
    pub spacing: f32,
}

/// Evenly spread starting points, so a layout is the same every time.
fn seed(n: usize) -> Vec<[f32; 2]> {
    let radius = ((n as f32).sqrt() * 30.0).max(50.0);
    (0..n)
        .map(|i| {
            let angle = i as f32 * 2.399_963;
            let distance = radius * ((i as f32 + 0.5) / n as f32).sqrt();
            [angle.cos() * distance, angle.sin() * distance]
        })
        .collect()
}

/// Node positions for `n` nodes joined by `edges`.
pub fn run(n: usize, edges: &[(usize, usize)], settings: Settings) -> Vec<[f32; 2]> {
    let mut at = seed(n);
    if n < 2 {
        return at;
    }
    let t = ((settings.spacing - SPACING.0) / (SPACING.1 - SPACING.0)).clamp(0.0, 1.0);
    let repulsion = settings.spacing.clamp(SPACING.0, SPACING.1);
    let gravity = 1.6 - t;
    let mut mass = vec![1.0_f32; n];
    for &(a, b) in edges {
        mass[a] += 1.0;
        mass[b] += 1.0;
    }
    let iterations = settings.iterations.clamp(ITERATIONS.0, ITERATIONS.1) as usize;
    // Large graphs settle well before the asked count.
    let iterations = if n > 800 { iterations.min(500) } else { iterations };
    let mut force = vec![[0.0_f32; 2]; n];
    let mut last = force.clone();
    let mut speed = 1.0_f32;
    for _ in 0..iterations {
        let tree = Tree::build(&at, &mass);
        for i in 0..n {
            let mut f = tree.repulsion(i, at[i], mass[i], repulsion);
            // Strong gravity: it grows with the distance, so nothing drifts off.
            let pull = gravity * mass[i];
            f[0] -= at[i][0] * pull * (repulsion / 100.0).min(1.0);
            f[1] -= at[i][1] * pull * (repulsion / 100.0).min(1.0);
            force[i] = f;
        }
        for &(a, b) in edges {
            let d = [at[b][0] - at[a][0], at[b][1] - at[a][1]];
            for axis in 0..2 {
                force[a][axis] += d[axis];
                force[b][axis] -= d[axis];
            }
        }
        // Adaptive speed: slow down where nodes swing back and forth.
        let (mut swinging, mut traction) = (0.0_f32, 0.0_f32);
        for i in 0..n {
            let swing = (force[i][0] - last[i][0]).hypot(force[i][1] - last[i][1]);
            let hold = (force[i][0] + last[i][0]).hypot(force[i][1] + last[i][1]) / 2.0;
            swinging += mass[i] * swing;
            traction += mass[i] * hold;
        }
        let wanted = traction / swinging.max(1e-6);
        speed += (wanted - speed).min(0.5 * speed);
        for i in 0..n {
            let swing = (force[i][0] - last[i][0]).hypot(force[i][1] - last[i][1]);
            let size = force[i][0].hypot(force[i][1]).max(1e-6);
            let step = (speed / (2.0 * (1.0 + speed * (mass[i] * swing).sqrt()))).min(10.0 / size);
            at[i][0] += force[i][0] * step;
            at[i][1] += force[i][1] * step;
        }
        std::mem::swap(&mut last, &mut force);
    }
    at
}

/// Pushes apart circles of `radius` that overlap, keeping `margin` between them.
pub fn separate(at: &mut [[f32; 2]], radius: &[f32], margin: f32, passes: usize) {
    let widest = radius.iter().copied().fold(0.0_f32, f32::max);
    let cell = (2.0 * widest + margin).max(1.0);
    let key = |p: [f32; 2]| ((p[0] / cell).floor() as i32, (p[1] / cell).floor() as i32);
    for _ in 0..passes {
        let mut grid: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
        for (i, p) in at.iter().enumerate() {
            grid.entry(key(*p)).or_default().push(i);
        }
        let mut moved = false;
        for i in 0..at.len() {
            let (cx, cy) = key(at[i]);
            for x in cx - 1..=cx + 1 {
                for y in cy - 1..=cy + 1 {
                    for &j in grid.get(&(x, y)).map_or(&[][..], Vec::as_slice) {
                        if j <= i {
                            continue;
                        }
                        let (dx, dy) = (at[j][0] - at[i][0], at[j][1] - at[i][1]);
                        let distance = dx.hypot(dy);
                        let want = radius[i] + radius[j] + margin;
                        if distance >= want {
                            continue;
                        }
                        let (ux, uy) = if distance > 0.001 {
                            (dx / distance, dy / distance)
                        } else {
                            (1.0, 0.0)
                        };
                        let push = (want - distance) / 2.0;
                        at[i] = [at[i][0] - ux * push, at[i][1] - uy * push];
                        at[j] = [at[j][0] + ux * push, at[j][1] + uy * push];
                        moved = true;
                    }
                }
            }
        }
        if !moved {
            break;
        }
    }
}
