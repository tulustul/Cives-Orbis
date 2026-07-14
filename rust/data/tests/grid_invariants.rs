//! Topology, geometry, and determinism invariants for `SphereGrid`.

use std::collections::HashSet;

use data::{CellId, SphereGrid};
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

const SIZES: [u32; 2] = [500, 2000];
const SEED: u64 = 42;

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn f64v(v: [f32; 3]) -> [f64; 3] {
    [v[0] as f64, v[1] as f64, v[2] as f64]
}

/// Coefficient of variation (std / mean) of Delaunay edge chord lengths — the
/// edge-length uniformity metric the spring relaxation is meant to minimize.
fn edge_length_cov(grid: &SphereGrid) -> f64 {
    let lengths: Vec<f64> = grid
        .edge_cells
        .iter()
        .map(|&[a, b]| {
            let pa = f64v(grid.centers[a.0 as usize]);
            let pb = f64v(grid.centers[b.0 as usize]);
            let d = [pa[0] - pb[0], pa[1] - pb[1], pa[2] - pb[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .collect();
    let n = lengths.len() as f64;
    let mean = lengths.iter().sum::<f64>() / n;
    let variance = lengths.iter().map(|l| (l - mean) * (l - mean)).sum::<f64>() / n;
    variance.sqrt() / mean
}

/// Lengths of the Voronoi boundary edges (corner-to-corner) — the *visible* cell
/// edges, whose short tail (slivers) is what the Lloyd-finish pass suppresses.
fn voronoi_edge_lengths(grid: &SphereGrid) -> Vec<f64> {
    grid.edge_corners
        .iter()
        .map(|&[a, b]| {
            let pa = f64v(grid.corners[a.0 as usize]);
            let pb = f64v(grid.corners[b.0 as usize]);
            let d = [pa[0] - pb[0], pa[1] - pb[1], pa[2] - pb[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .collect()
}

/// Spherical triangle area via the van Oosterom–Strackee solid-angle formula.
fn triangle_area(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let numerator = dot(a, cross(b, c)).abs();
    let denominator = 1.0 + dot(a, b) + dot(b, c) + dot(c, a);
    2.0 * (numerator).atan2(denominator)
}

fn cell_area(grid: &SphereGrid, cell: CellId) -> f64 {
    let center = f64v(grid.centers[cell.0 as usize]);
    let corners = grid.corners_of(cell);
    (0..corners.len())
        .map(|i| {
            let a = f64v(grid.corners[corners[i].0 as usize]);
            let b = f64v(grid.corners[corners[(i + 1) % corners.len()].0 as usize]);
            triangle_area(center, a, b)
        })
        .sum()
}

#[test]
fn euler_formula_and_valence() {
    for size in SIZES {
        let grid = SphereGrid::build(size, SEED);
        let cells = grid.cell_count as i64;
        let edges = grid.edge_count() as i64;
        let corners = grid.corner_count() as i64;
        assert_eq!(cells - edges + corners, 2, "Euler formula at {size}");
        assert_eq!(2 * edges, 3 * corners, "valence-3 corners at {size}");
        let degree_sum: usize = grid.cells().map(|c| grid.degree(c)).sum();
        assert_eq!(degree_sum as i64, 2 * edges, "degree sum at {size}");
    }
}

#[test]
fn neighbors_are_symmetric_unique_and_proper() {
    for size in SIZES {
        let grid = SphereGrid::build(size, SEED);
        for c in grid.cells() {
            let neighbours = grid.neighbours(c);
            let unique: HashSet<_> = neighbours.iter().collect();
            assert_eq!(unique.len(), neighbours.len(), "duplicate neighbour of {c:?}");
            assert!(!neighbours.contains(&c), "self-loop at {c:?}");
            assert!(neighbours.len() >= 4, "degenerate degree at {c:?}");
            for &n in neighbours {
                assert!(
                    grid.neighbours(n).contains(&c),
                    "asymmetric edge {c:?} -> {n:?}"
                );
            }
        }
    }
}

#[test]
fn corner_cells_are_pairwise_adjacent() {
    let grid = SphereGrid::build(SIZES[0], SEED);
    for cells in &grid.corner_cells {
        assert!(cells[0] < cells[1] && cells[1] < cells[2], "unsorted {cells:?}");
        for (a, b) in [(0, 1), (1, 2), (0, 2)] {
            assert!(
                grid.neighbours(cells[a]).contains(&cells[b]),
                "corner cells not adjacent: {cells:?}"
            );
        }
    }
}

#[test]
fn csr_lists_are_aligned() {
    let grid = SphereGrid::build(SIZES[0], SEED);
    for c in grid.cells() {
        let neighbours = grid.neighbours(c);
        let edges = grid.edges_of(c);
        let corners = grid.corners_of(c);
        let degree = neighbours.len();
        assert_eq!(edges.len(), degree);
        assert_eq!(corners.len(), degree);
        for i in 0..degree {
            let n = neighbours[i];
            let expected = [c.min(n), c.max(n)];
            assert_eq!(
                grid.edge_cells[edges[i].0 as usize], expected,
                "edge slot {i} of {c:?} joins the wrong cells"
            );
            assert_eq!(grid.edge_between(c, n), Some(edges[i]));
            let pair: HashSet<_> = grid.edge_corners[edges[i].0 as usize].into_iter().collect();
            let loop_pair: HashSet<_> =
                [corners[i], corners[(i + 1) % degree]].into_iter().collect();
            assert_eq!(pair, loop_pair, "edge slot {i} of {c:?} corner pair");
        }
    }
}

#[test]
fn corner_loops_are_ccw_from_outside() {
    let grid = SphereGrid::build(SIZES[0], SEED);
    for c in grid.cells() {
        let center = f64v(grid.centers[c.0 as usize]);
        let corners = grid.corners_of(c);
        for i in 0..corners.len() {
            let a = f64v(grid.corners[corners[i].0 as usize]);
            let b = f64v(grid.corners[corners[(i + 1) % corners.len()].0 as usize]);
            assert!(
                dot(cross(a, b), center) > 0.0,
                "corner loop of {c:?} not CCW at slot {i}"
            );
        }
    }
}

#[test]
fn cell_areas_tile_the_sphere_evenly() {
    let grid = SphereGrid::build(2000, SEED);
    let areas: Vec<f64> = grid.cells().map(|c| cell_area(&grid, c)).collect();
    let total: f64 = areas.iter().sum();
    let sphere = 4.0 * std::f64::consts::PI;
    assert!(
        (total - sphere).abs() / sphere < 1e-3,
        "areas sum to {total}, expected {sphere}"
    );
    let max = areas.iter().cloned().fold(f64::MIN, f64::max);
    let min = areas.iter().cloned().fold(f64::MAX, f64::min);
    assert!(max / min < 3.0, "area spread too high: {}", max / min);
}

#[test]
fn edge_lengths_are_nearly_uniform() {
    let grid = SphereGrid::build(2000, SEED);
    let cov = edge_length_cov(&grid);
    // Delaunay (cell-spacing) CoV: the spring pass holds this near ~0.108 even
    // after the Lloyd finish partially re-regularizes.
    assert!(cov < 0.115, "edge-length CoV too high: {cov}");
}

#[test]
fn voronoi_edges_have_no_slivers() {
    let grid = SphereGrid::build(2000, SEED);
    let lengths = voronoi_edge_lengths(&grid);
    let n = lengths.len() as f64;
    let mean = lengths.iter().sum::<f64>() / n;
    let variance = lengths.iter().map(|l| (l - mean) * (l - mean)).sum::<f64>() / n;
    let cov = variance.sqrt() / mean;
    // Fraction of visible edges shorter than 20% of the mean — the slivers the
    // user saw. The Lloyd finish keeps this tiny (~0.1%); spring-only left ~1%.
    let slivers = lengths.iter().filter(|&&l| l < 0.2 * mean).count() as f64 / n;
    assert!(cov < 0.28, "Voronoi edge CoV too high: {cov}");
    assert!(slivers < 0.005, "too many sliver edges: {:.3}%", slivers * 100.0);
}

#[test]
fn build_is_deterministic() {
    assert_eq!(SphereGrid::build(1000, 7), SphereGrid::build(1000, 7));
    assert_ne!(SphereGrid::build(1000, 7), SphereGrid::build(1000, 8));
}

#[test]
fn topology_matches_golden_hash() {
    let grid = SphereGrid::build(500, SEED);
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |value: u32| {
        for byte in value.to_le_bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mix(grid.cell_count);
    for c in grid.cells() {
        for &n in grid.neighbours(c) {
            mix(n.0);
        }
        for &e in grid.edges_of(c) {
            mix(e.0);
        }
        for &q in grid.corners_of(c) {
            mix(q.0);
        }
    }
    for cells in &grid.corner_cells {
        cells.iter().for_each(|c| mix(c.0));
    }
    assert_eq!(hash, GOLDEN_TOPOLOGY_HASH, "topology changed: 0x{hash:016x}");
}

/// Snapshot of `build(500, 42)`; an intentional algorithm change may update it.
const GOLDEN_TOPOLOGY_HASH: u64 = 0x6d9a_68da_19bd_4e62;

#[test]
fn nearest_cell_matches_brute_force() {
    let grid = SphereGrid::build(2000, SEED);
    let mut rng = Pcg64Mcg::seed_from_u64(99);
    for _ in 0..1000 {
        let z: f64 = rng.random::<f64>() * 2.0 - 1.0;
        let angle: f64 = rng.random::<f64>() * std::f64::consts::TAU;
        let r = (1.0 - z * z).sqrt();
        let direction = [(r * angle.cos()) as f32, (r * angle.sin()) as f32, z as f32];
        let expected = grid
            .cells()
            .max_by(|&a, &b| {
                dot(f64v(grid.centers[a.0 as usize]), f64v(direction))
                    .partial_cmp(&dot(f64v(grid.centers[b.0 as usize]), f64v(direction)))
                    .unwrap()
            })
            .unwrap();
        assert_eq!(grid.nearest_cell(direction), expected);
    }
}

#[test]
fn cells_within_basics() {
    let grid = SphereGrid::build(SIZES[0], SEED);
    let cell = CellId(17);
    assert_eq!(grid.cells_within(cell, 0), vec![cell]);
    let mut ring1: Vec<CellId> = grid.neighbours(cell).to_vec();
    ring1.push(cell);
    ring1.sort();
    assert_eq!(grid.cells_within(cell, 1), ring1);
}

#[test]
fn hop_lower_bound_is_admissible() {
    let grid = SphereGrid::build(1000, SEED);
    for source in [CellId(0), CellId(123), CellId(999)] {
        // Full BFS from the source.
        let mut distance = vec![u32::MAX; grid.cell_count as usize];
        distance[source.0 as usize] = 0;
        let mut frontier = vec![source];
        let mut hops = 0;
        while !frontier.is_empty() {
            hops += 1;
            let mut next = Vec::new();
            for &c in &frontier {
                for &n in grid.neighbours(c) {
                    if distance[n.0 as usize] == u32::MAX {
                        distance[n.0 as usize] = hops;
                        next.push(n);
                    }
                }
            }
            frontier = next;
        }
        for target in grid.cells() {
            assert!(
                grid.hop_lower_bound(source, target) <= distance[target.0 as usize],
                "heuristic overestimates {source:?} -> {target:?}"
            );
        }
    }
}
