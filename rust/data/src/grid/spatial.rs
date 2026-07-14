//! Spatial queries on a `SphereGrid`: exact nearest-cell lookup (greedy walk
//! on the Delaunay graph from a coarse hint grid), hop-limited BFS
//! neighborhoods, and the admissible hop lower bound used by A*.

use std::collections::HashSet;
use std::f64::consts::{PI, TAU};

use super::builder::{HINT_COLS, HINT_ROWS};
use super::vec3::*;
use super::{CellId, SphereGrid};

impl SphereGrid {
    /// The cell whose Voronoi region contains `direction` (nearest site).
    pub fn nearest_cell(&self, direction: [f32; 3]) -> CellId {
        let d = normalize(from_f32(direction));
        self.descend(self.hint(d), d)
    }

    /// `nearest_cell` seeded from a caller-provided start (e.g. the previous
    /// query's result when scanning coherently); exactness is unaffected.
    pub fn nearest_cell_from(&self, start: CellId, direction: [f32; 3]) -> CellId {
        self.descend(start, normalize(from_f32(direction)))
    }

    fn hint(&self, direction: V3) -> CellId {
        let latitude = direction[2].clamp(-1.0, 1.0).asin();
        let longitude = direction[1].atan2(direction[0]).rem_euclid(TAU);
        let row = (((latitude / PI + 0.5) * HINT_ROWS as f64) as u32).min(HINT_ROWS - 1);
        let col = ((longitude / TAU * HINT_COLS as f64) as u32).min(HINT_COLS - 1);
        self.start_hints[(row * HINT_COLS + col) as usize]
    }

    /// Greedy ascent of `dot(center, direction)` over the Delaunay graph;
    /// greedy routing on a Delaunay triangulation reaches the nearest site.
    fn descend(&self, start: CellId, direction: V3) -> CellId {
        let score = |c: CellId| dot(from_f32(self.centers[c.0 as usize]), direction);
        let mut current = start;
        let mut best = score(current);
        loop {
            let mut improved = false;
            for &neighbour in self.neighbours(current) {
                let s = score(neighbour);
                if s > best {
                    best = s;
                    current = neighbour;
                    improved = true;
                }
            }
            if !improved {
                return current;
            }
        }
    }

    /// All cells within `hops` BFS steps of `cell` (inclusive), sorted.
    pub fn cells_within(&self, cell: CellId, hops: u32) -> Vec<CellId> {
        let mut visited: HashSet<CellId> = HashSet::from([cell]);
        let mut frontier = vec![cell];
        for _ in 0..hops {
            let mut next = Vec::new();
            for &c in &frontier {
                for &neighbour in self.neighbours(c) {
                    if visited.insert(neighbour) {
                        next.push(neighbour);
                    }
                }
            }
            frontier = next;
        }
        let mut result: Vec<CellId> = visited.into_iter().collect();
        result.sort();
        result
    }

    /// Lower bound on the BFS hop distance between two cells: no hop spans
    /// more than `max_edge_arc`, so `arc / max_edge_arc` hops are needed.
    pub fn hop_lower_bound(&self, a: CellId, b: CellId) -> u32 {
        if a == b {
            return 0;
        }
        let arc = angle_between(
            from_f32(self.centers[a.0 as usize]),
            from_f32(self.centers[b.0 as usize]),
        );
        // The slack absorbs acos noise; erring low keeps the bound admissible.
        (arc / self.max_edge_arc as f64 - 1e-6).ceil().max(0.0) as u32
    }
}
