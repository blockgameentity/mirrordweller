//! A quadtree that stands in for far groups of nodes (Barnes-Hut).

/// A group this narrow next to its distance counts as one body.
const THETA: f32 = 0.8;
const DEPTH: usize = 24;

#[derive(Default)]
struct Cell {
    center: [f32; 2],
    half: f32,
    mass: f32,
    /// Sum of position times mass.
    moment: [f32; 2],
    children: Option<usize>,
    body: Option<usize>,
}

pub struct Tree {
    cells: Vec<Cell>,
}

impl Tree {
    pub fn build(at: &[[f32; 2]], mass: &[f32]) -> Self {
        let mut low = [f32::MAX; 2];
        let mut high = [f32::MIN; 2];
        for p in at {
            for axis in 0..2 {
                low[axis] = low[axis].min(p[axis]);
                high[axis] = high[axis].max(p[axis]);
            }
        }
        let root = Cell {
            center: [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0],
            half: ((high[0] - low[0]).max(high[1] - low[1]) / 2.0).max(1.0),
            ..Cell::default()
        };
        let mut tree = Self { cells: vec![root] };
        for i in 0..at.len() {
            tree.insert(0, i, at, mass, 0);
        }
        tree
    }

    fn quadrant(&self, cell: usize, p: [f32; 2]) -> usize {
        let c = self.cells[cell].center;
        usize::from(p[0] > c[0]) + 2 * usize::from(p[1] > c[1])
    }

    fn split(&mut self, cell: usize) -> usize {
        let first = self.cells.len();
        let (center, half) = (self.cells[cell].center, self.cells[cell].half / 2.0);
        for quadrant in 0..4 {
            let sign = |bit: usize| if quadrant & bit == 0 { -half } else { half };
            self.cells.push(Cell {
                center: [center[0] + sign(1), center[1] + sign(2)],
                half,
                ..Cell::default()
            });
        }
        self.cells[cell].children = Some(first);
        first
    }

    fn insert(&mut self, cell: usize, i: usize, at: &[[f32; 2]], mass: &[f32], depth: usize) {
        let empty = self.cells[cell].mass == 0.0;
        self.cells[cell].mass += mass[i];
        self.cells[cell].moment[0] += at[i][0] * mass[i];
        self.cells[cell].moment[1] += at[i][1] * mass[i];
        if empty {
            self.cells[cell].body = Some(i);
            return;
        }
        // Coincident points stay merged rather than splitting forever.
        if depth >= DEPTH {
            return;
        }
        let first = match self.cells[cell].children {
            Some(first) => first,
            None => {
                let first = self.split(cell);
                if let Some(other) = self.cells[cell].body.take() {
                    let quadrant = self.quadrant(cell, at[other]);
                    self.insert(first + quadrant, other, at, mass, depth + 1);
                }
                first
            }
        };
        let quadrant = self.quadrant(cell, at[i]);
        self.insert(first + quadrant, i, at, mass, depth + 1);
    }

    /// The push on node `i`: `k * mass * other / distance`, away from others.
    pub fn repulsion(&self, i: usize, p: [f32; 2], mass: f32, k: f32) -> [f32; 2] {
        let mut force = [0.0, 0.0];
        let mut stack = vec![0];
        while let Some(index) = stack.pop() {
            let cell = &self.cells[index];
            if cell.mass == 0.0 || cell.body == Some(i) {
                continue;
            }
            let center = [cell.moment[0] / cell.mass, cell.moment[1] / cell.mass];
            let (dx, dy) = (p[0] - center[0], p[1] - center[1]);
            let square = dx * dx + dy * dy;
            let far = (cell.half * 2.0).powi(2) < THETA * THETA * square;
            match cell.children {
                Some(first) if !far => stack.extend(first..first + 4),
                _ => {
                    let push = k * mass * cell.mass / square.max(0.01);
                    force[0] += dx * push;
                    force[1] += dy * push;
                }
            }
        }
        force
    }
}
