//! `SphereGrid` construction: seeded Fibonacci lattice + jitter, then relaxation
//! (Lloyd warm-up → Delaunay-edge spring for uniform spacing → Lloyd finish for
//! regular, sliver-free Voronoi cells), spherical Delaunay via stereographic
//! projection + `delaunator` (planar Delaunay of the projection + a fan over the
//! hull equals the spherical Delaunay), then CSR topology assembly.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use super::vec3::*;
use super::{CellId, CornerId, EdgeId, SphereGrid};

/// Salt separating grid-construction randomness from other seed consumers.
const GRID_SALT: u64 = 0x0610_BE61_1D50;
/// Lloyd (centroidal-Voronoi) warm-up iterations: settle cells toward equal
/// area and erase the Fibonacci spiral before edge-length equalization.
const LLOYD_ITERATIONS: usize = 2;
/// Force/spring relaxation iterations that drive Delaunay edge lengths toward
/// uniform (equivalently, the dual Voronoi cells toward regular hexagons).
const SPRING_ITERATIONS: usize = 12;
/// Per-step spring gain, as a fraction of the mean edge length. Small enough to
/// converge without oscillation across the full 500..50000 cell range.
const SPRING_STEP: f64 = 0.75;
/// Lloyd (centroidal-Voronoi) finishing iterations, applied last so the Voronoi
/// cells end regular — this is what keeps corner-to-corner (visible) edges from
/// collapsing into slivers.
const LLOYD_FINISH_ITERATIONS: usize = 10;
/// Jitter radius as a fraction of the mean cell spacing.
const JITTER_FRACTION: f64 = 0.35;
/// `nearest_cell` hint grid resolution (longitude columns × latitude rows).
pub(super) const HINT_COLS: u32 = 32;
pub(super) const HINT_ROWS: u32 = 16;

impl SphereGrid {
    /// Deterministically builds the tessellation for `(cell_count, seed)`.
    pub fn build(cell_count: u32, seed: u64) -> SphereGrid {
        assert!(cell_count >= 32, "SphereGrid needs at least 32 cells");
        let mut points = fibonacci_points(cell_count as usize);
        jitter(&mut points, seed);
        // Warm start: equal-area Lloyd relaxation on a clean triangulation.
        for _ in 0..LLOYD_ITERATIONS {
            let triangles = spherical_triangulation(&points);
            points = relax(&points, &triangles);
        }
        // Equalize Delaunay edge lengths (uniform cell spacing).
        for _ in 0..SPRING_ITERATIONS {
            let triangles = spherical_triangulation(&points);
            points = spring_relax(&points, &triangles);
        }
        // Finish with Lloyd so the Voronoi cells end regular (no sliver edges).
        for _ in 0..LLOYD_FINISH_ITERATIONS {
            let triangles = spherical_triangulation(&points);
            points = relax(&points, &triangles);
        }
        let triangles = spherical_triangulation(&points);
        assemble(&points, &triangles)
    }
}

/// Near-uniform point distribution: the classic Fibonacci sphere lattice.
fn fibonacci_points(count: usize) -> Vec<V3> {
    let golden_angle = PI * (3.0 - 5f64.sqrt());
    (0..count)
        .map(|i| {
            let z = 1.0 - 2.0 * (i as f64 + 0.5) / count as f64;
            let radius = (1.0 - z * z).sqrt();
            let angle = golden_angle * i as f64;
            [radius * angle.cos(), radius * angle.sin(), z]
        })
        .collect()
}

/// Breaks the lattice's visible spirals with a small seeded tangent offset.
fn jitter(points: &mut [V3], seed: u64) {
    let mut rng = Pcg64Mcg::seed_from_u64(seed ^ GRID_SALT);
    let spacing = (4.0 * PI / points.len() as f64).sqrt();
    for point in points.iter_mut() {
        let (east, north) = tangent_basis(*point);
        let angle = rng.random::<f64>() * TAU;
        let radius = rng.random::<f64>().sqrt() * JITTER_FRACTION * spacing;
        let offset = add(
            scale(east, radius * angle.cos()),
            scale(north, radius * angle.sin()),
        );
        *point = normalize(add(*point, offset));
    }
}

/// Spherical Delaunay triangle list, each triangle CCW viewed from outside.
fn spherical_triangulation(points: &[V3]) -> Vec<[u32; 3]> {
    // Rotate point 0 onto the north pole and project everything else from it;
    // point 0 goes to infinity, so its triangles are exactly the hull fan.
    let (east, north) = tangent_basis(points[0]);
    let rotation = [east, north, points[0]];
    let rotate = |p: V3| -> V3 {
        [
            dot(rotation[0], p),
            dot(rotation[1], p),
            dot(rotation[2], p),
        ]
    };
    let projected: Vec<delaunator::Point> = points[1..]
        .iter()
        .map(|&p| {
            let q = rotate(p);
            let d = 1.0 - q[2];
            delaunator::Point {
                x: q[0] / d,
                y: q[1] / d,
            }
        })
        .collect();
    let planar = delaunator::triangulate(&projected);

    let mut triangles: Vec<[u32; 3]> =
        Vec::with_capacity(planar.triangles.len() / 3 + planar.hull.len());
    for t in planar.triangles.chunks_exact(3) {
        triangles.push([t[0] as u32 + 1, t[1] as u32 + 1, t[2] as u32 + 1]);
    }
    for (i, &h) in planar.hull.iter().enumerate() {
        let next = planar.hull[(i + 1) % planar.hull.len()];
        triangles.push([0, h as u32 + 1, next as u32 + 1]);
    }
    for triangle in &mut triangles {
        let a = points[triangle[0] as usize];
        let b = points[triangle[1] as usize];
        let c = points[triangle[2] as usize];
        if dot(cross(sub(b, a), sub(c, a)), add(add(a, b), c)) < 0.0 {
            triangle.swap(1, 2);
        }
    }
    triangles
}

/// Circumcenter of a spherical triangle, on the same side as its vertices.
fn circumcenter(a: V3, b: V3, c: V3) -> V3 {
    let n = normalize(cross(sub(b, a), sub(c, a)));
    if dot(n, add(add(a, b), c)) < 0.0 { scale(n, -1.0) } else { n }
}

/// One Lloyd step: move every site to the (vertex-mean approximated) centroid
/// of its Voronoi cell, i.e. the mean of its incident triangle circumcenters.
fn relax(points: &[V3], triangles: &[[u32; 3]]) -> Vec<V3> {
    let mut sums: Vec<V3> = vec![[0.0; 3]; points.len()];
    for triangle in triangles {
        let center = circumcenter(
            points[triangle[0] as usize],
            points[triangle[1] as usize],
            points[triangle[2] as usize],
        );
        for &v in triangle {
            sums[v as usize] = add(sums[v as usize], center);
        }
    }
    sums.into_iter().map(normalize).collect()
}

/// One force/spring relaxation step aimed at equal-length Delaunay edges. Every
/// edge is a spring whose rest length is the current mean edge length; each
/// endpoint is pushed along the chord toward that rest length. The net per-site
/// force is averaged over the site's degree, projected onto the tangent plane,
/// stepped by a fraction of the mean spacing, and renormalized onto the sphere.
fn spring_relax(points: &[V3], triangles: &[[u32; 3]]) -> Vec<V3> {
    // Unique undirected edges in triangle-index order. On a closed sphere every
    // edge is (a, b) in one triangle and (b, a) in the other, so keeping only
    // the ascending direction yields each edge exactly once, deterministically.
    let mut edges: Vec<(u32, u32)> = Vec::with_capacity(triangles.len() * 3 / 2);
    for triangle in triangles {
        for k in 0..3 {
            let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
            if a < b {
                edges.push((a, b));
            }
        }
    }

    // Shared spring rest length: this iteration's mean chord length.
    let mut rest = 0.0;
    for &(a, b) in &edges {
        rest += length(sub(points[a as usize], points[b as usize]));
    }
    rest /= edges.len() as f64;

    // Accumulate spring forces (relative stretch along each chord) and degree.
    let mut forces: Vec<V3> = vec![[0.0; 3]; points.len()];
    let mut degree: Vec<f64> = vec![0.0; points.len()];
    for &(a, b) in &edges {
        let delta = sub(points[a as usize], points[b as usize]); // a - b
        let len = length(delta);
        // Long edges (>rest) pull endpoints together, short edges push apart.
        let push = scale(delta, (len - rest) / (rest * len));
        forces[a as usize] = sub(forces[a as usize], push);
        forces[b as usize] = add(forces[b as usize], push);
        degree[a as usize] += 1.0;
        degree[b as usize] += 1.0;
    }

    // Degree-average, drop the radial component, step, renormalize.
    points
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let f = scale(forces[i], 1.0 / degree[i]);
            let tangent = sub(f, scale(p, dot(f, p)));
            normalize(add(p, scale(tangent, SPRING_STEP * rest)))
        })
        .collect()
}

/// Builds the full CSR topology from an oriented spherical triangle list.
fn assemble(points: &[V3], triangles: &[[u32; 3]]) -> SphereGrid {
    let cell_count = points.len() as u32;

    // Directed Delaunay edge (a, b) -> the triangle containing it (lookups
    // only — never iterated, so determinism is unaffected).
    let mut directed: HashMap<(u32, u32), u32> = HashMap::with_capacity(triangles.len() * 3);
    let mut incident = vec![u32::MAX; points.len()];
    for (ti, triangle) in triangles.iter().enumerate() {
        for k in 0..3 {
            let a = triangle[k];
            let b = triangle[(k + 1) % 3];
            let previous = directed.insert((a, b), ti as u32);
            debug_assert!(previous.is_none(), "non-manifold directed edge");
            incident[a as usize] = ti as u32;
        }
    }

    // Walk CCW around every cell. A CCW triangle (c, u, w) covers the sector
    // from neighbor u to neighbor w; the next triangle CCW shares edge (c, w).
    let mut neighbor_offsets = Vec::with_capacity(points.len() + 1);
    let mut neighbors: Vec<CellId> = Vec::new();
    let mut cell_corners: Vec<CornerId> = Vec::new();
    neighbor_offsets.push(0u32);
    let mut walk_neighbors: Vec<u32> = Vec::new();
    let mut walk_triangles: Vec<u32> = Vec::new();
    for c in 0..cell_count {
        walk_neighbors.clear();
        walk_triangles.clear();
        let start = incident[c as usize];
        let mut t = start;
        loop {
            let triangle = triangles[t as usize];
            let k = triangle.iter().position(|&v| v == c).unwrap();
            let u = triangle[(k + 1) % 3];
            let w = triangle[(k + 2) % 3];
            walk_neighbors.push(u);
            walk_triangles.push(t);
            t = directed[&(c, w)];
            if t == start {
                break;
            }
        }
        neighbors.extend(walk_neighbors.iter().map(|&u| CellId(u)));
        // Edge i (toward neighbor i) is shared by triangles i-1 and i of the
        // walk; storing the loop rotated right by one makes its corner pair
        // (corners_of(c)[i], corners_of(c)[(i+1) % degree]).
        let degree = walk_triangles.len();
        for i in 0..degree {
            cell_corners.push(CornerId(walk_triangles[(i + degree - 1) % degree]));
        }
        neighbor_offsets.push(neighbors.len() as u32);
    }

    // Corners: one per Delaunay triangle.
    let mut corners = Vec::with_capacity(triangles.len());
    let mut corner_cells = Vec::with_capacity(triangles.len());
    for triangle in triangles {
        corners.push(to_f32(circumcenter(
            points[triangle[0] as usize],
            points[triangle[1] as usize],
            points[triangle[2] as usize],
        )));
        let mut cells = [
            CellId(triangle[0]),
            CellId(triangle[1]),
            CellId(triangle[2]),
        ];
        cells.sort();
        corner_cells.push(cells);
    }

    // Edges: enumerate deterministically in cell-then-slot order.
    let mut edge_ids: HashMap<(u32, u32), EdgeId> = HashMap::new();
    let mut edge_cells: Vec<[CellId; 2]> = Vec::new();
    let mut edge_corners: Vec<[CornerId; 2]> = Vec::new();
    let mut cell_edges: Vec<EdgeId> = vec![EdgeId(u32::MAX); neighbors.len()];
    for c in 0..cell_count {
        let range = neighbor_offsets[c as usize] as usize..neighbor_offsets[c as usize + 1] as usize;
        let degree = range.len();
        for (i, slot) in range.clone().enumerate() {
            let u = neighbors[slot].0;
            let key = (c.min(u), c.max(u));
            let id = *edge_ids.entry(key).or_insert_with(|| {
                let id = EdgeId(edge_cells.len() as u32);
                edge_cells.push([CellId(key.0), CellId(key.1)]);
                edge_corners.push([
                    cell_corners[range.start + i],
                    cell_corners[range.start + (i + 1) % degree],
                ]);
                id
            });
            cell_edges[slot] = id;
        }
    }

    // Corner adjacency: neighbors across each Delaunay edge, aligned pairs.
    let mut corner_adjacent = Vec::with_capacity(triangles.len());
    let mut corner_edges = Vec::with_capacity(triangles.len());
    for triangle in triangles {
        let mut adjacent = [CornerId(0); 3];
        let mut edges = [EdgeId(0); 3];
        for k in 0..3 {
            let a = triangle[k];
            let b = triangle[(k + 1) % 3];
            adjacent[k] = CornerId(directed[&(b, a)]);
            edges[k] = edge_ids[&(a.min(b), a.max(b))];
        }
        corner_adjacent.push(adjacent);
        corner_edges.push(edges);
    }

    // Heuristic divisor and hint grid, both from the *stored* f32 centers so
    // runtime queries are consistent with the recorded bound.
    let centers: Vec<[f32; 3]> = points.iter().map(|&p| to_f32(p)).collect();
    let max_edge_arc = edge_cells
        .iter()
        .map(|&[a, b]| {
            angle_between(from_f32(centers[a.0 as usize]), from_f32(centers[b.0 as usize]))
        })
        .fold(0.0f64, f64::max)
        * (1.0 + 1e-6);

    let mut start_hints = Vec::with_capacity((HINT_COLS * HINT_ROWS) as usize);
    for row in 0..HINT_ROWS {
        for col in 0..HINT_COLS {
            let latitude = ((row as f64 + 0.5) / HINT_ROWS as f64 - 0.5) * PI;
            let longitude = (col as f64 + 0.5) / HINT_COLS as f64 * TAU;
            let direction = [
                latitude.cos() * longitude.cos(),
                latitude.cos() * longitude.sin(),
                latitude.sin(),
            ];
            let best = centers
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| {
                    dot(from_f32(**a), direction)
                        .partial_cmp(&dot(from_f32(**b), direction))
                        .unwrap()
                })
                .unwrap()
                .0;
            start_hints.push(CellId(best as u32));
        }
    }

    SphereGrid {
        cell_count,
        centers,
        neighbor_offsets,
        neighbors,
        cell_edges,
        cell_corners,
        corners,
        corner_cells,
        corner_adjacent,
        corner_edges,
        edge_cells,
        edge_corners,
        max_edge_arc: max_edge_arc as f32,
        start_hints,
    }
}
