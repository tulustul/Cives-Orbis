//! Deterministic decor placement on the sphere: mountain ridge/filler peaks
//! and per-cell tree scatter. Pure math — placement is seeded per mountain
//! component / per cell, so recomputing after an edit yields identical
//! instances for unchanged cells.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use bevy::prelude::*;
use data::{CellId, Climate, LandForm, MapData, SeaLevel};
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use crate::globe::CELL_SPACING;
use crate::quads::DecorLayer;
use crate::rivers::corner_position;

// Display proportions of the original art; the ktx2 layers are stretched to
// power-of-two and rendered through the quad size, so these still apply.
pub(crate) const MOUNTAIN_ASPECT: f32 = 195.0 / 256.0;
pub(crate) const TREE_ASPECT: f32 = 212.0 / 226.0;

const RIDGE_SPRITE_WIDTH: f32 = 1.5 * CELL_SPACING;
const RIDGE_SPRITE_SPACING: f32 = 0.5 * CELL_SPACING;
const RIDGE_JITTER: f32 = 0.2 * CELL_SPACING;
/// Off-ridge filler peaks, one per component cell.
const FILLER_SPRITE_WIDTH: f32 = 1.0 * CELL_SPACING;
const FILLER_JITTER: f32 = 0.3 * CELL_SPACING;
const SIZE_VARIATION: f32 = 0.2;
const CHAIKIN_ITERATIONS: usize = 2;

const TREE_WIDTH: f32 = 0.35 * CELL_SPACING;
/// Mean world area per tree candidate (~37 candidates per full-density cell).
const TREE_AREA: f32 = 42.0 * 42.0;
/// Gaussian falloff of the forestness field (matches the terrain blend).
const FOREST_BLEND_SHARPNESS: f32 = 3.0;
/// Trees keep off the beach band (cell spacings; the beach fades out ≈ 0.3).
const TREE_COAST_MARGIN: f32 = 0.5;
/// Rivers carve a tree-free corridor this wide (world units from the
/// centerline).
const TREE_RIVER_MARGIN: f32 = 60.0;
const SEGMENT_GRID_CELL: f32 = 256.0;

/// One placed decor: a bottom-anchored billboard of `width` world units whose
/// height follows the layer's art aspect.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DecorInstance {
    /// World position on the sphere surface.
    pub base: Vec3,
    pub width: f32,
    pub layer: DecorLayer,
    pub flip_x: bool,
    /// Fog anchor.
    pub cell: CellId,
}

fn seeded_rng(key: impl Hash) -> Pcg64Mcg {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    Pcg64Mcg::seed_from_u64(hasher.finish())
}

/// Deterministic tangent frame at a unit direction.
fn tangent_frame(direction: Vec3) -> (Vec3, Vec3) {
    let reference = if direction.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
    let east = reference.cross(direction).normalize();
    (east, direction.cross(east))
}

/// Pushes a unit direction by a world-unit tangent offset, back onto the
/// sphere.
fn offset_on_sphere(direction: Vec3, offset: Vec2, radius: f32) -> Vec3 {
    let (east, north) = tangent_frame(direction);
    (direction + (east * offset.x + north * offset.y) / radius).normalize()
}

fn size_variation(rng: &mut Pcg64Mcg) -> f32 {
    1.0 + rng.random_range(-SIZE_VARIATION..=SIZE_VARIATION)
}

pub(crate) fn collect_mountains(
    map: &MapData,
    radius: f32,
    instances: &mut Vec<DecorInstance>,
) {
    for component in mountain_components(map) {
        let mut rng = seeded_rng(component[0].0);
        let ridge = smooth_polyline(&longest_tree_path(map, &component), CHAIKIN_ITERATIONS);

        for point in resample_polyline(&ridge, RIDGE_SPRITE_SPACING / radius) {
            let jitter = Vec2::new(
                rng.random_range(-RIDGE_JITTER..=RIDGE_JITTER),
                rng.random_range(-RIDGE_JITTER..=RIDGE_JITTER),
            );
            let direction = offset_on_sphere(point, jitter, radius);
            let width = RIDGE_SPRITE_WIDTH * size_variation(&mut rng);
            instances.push(DecorInstance {
                base: direction * radius,
                width,
                layer: DecorLayer::Mountain,
                flip_x: rng.random(),
                cell: map.grid.nearest_cell_from(component[0], direction.to_array()),
            });
        }

        for &cell in &component {
            let jitter = Vec2::new(
                rng.random_range(-FILLER_JITTER..=FILLER_JITTER),
                rng.random_range(-FILLER_JITTER..=FILLER_JITTER),
            );
            let center = Vec3::from(map.grid.centers[cell.0 as usize]);
            let direction = offset_on_sphere(center, jitter, radius);
            let width = FILLER_SPRITE_WIDTH * size_variation(&mut rng);
            instances.push(DecorInstance {
                base: direction * radius,
                width,
                layer: DecorLayer::Mountain,
                flip_x: rng.random(),
                cell,
            });
        }
    }
}

fn mountain_components(map: &MapData) -> Vec<Vec<CellId>> {
    let mut visited: HashSet<CellId> = HashSet::new();
    let mut components = Vec::new();
    for cell in map.grid.cells() {
        if map.get(cell).land_form != LandForm::Mountains || visited.contains(&cell) {
            continue;
        }
        let mut component = vec![cell];
        visited.insert(cell);
        let mut queue = vec![cell];
        while let Some(current) = queue.pop() {
            for &neighbour in map.grid.neighbours(current) {
                if map.get(neighbour).land_form != LandForm::Mountains {
                    continue;
                }
                if !visited.insert(neighbour) {
                    continue;
                }
                component.push(neighbour);
                queue.push(neighbour);
            }
        }
        components.push(component);
    }
    components
}

/// Longest path through the component's minimum spanning tree — the ridge
/// line the peaks follow. Works on unit directions; chord distances order
/// identically to arcs.
fn longest_tree_path(map: &MapData, component: &[CellId]) -> Vec<Vec3> {
    let centers: Vec<Vec3> = component
        .iter()
        .map(|&cell| Vec3::from(map.grid.centers[cell.0 as usize]))
        .collect();
    if centers.len() == 1 {
        return centers;
    }

    // Prim MST on cell centers; components are small so O(n²) is fine.
    let n = centers.len();
    let mut in_tree = vec![false; n];
    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); n];
    in_tree[0] = true;
    for _ in 1..n {
        let mut best = None;
        for from in 0..n {
            if !in_tree[from] {
                continue;
            }
            for to in 0..n {
                if in_tree[to] {
                    continue;
                }
                let cost = centers[from].distance_squared(centers[to]);
                if best.is_none_or(|(_, _, c)| cost < c) {
                    best = Some((from, to, cost));
                }
            }
        }
        let (from, to, _) = best.unwrap();
        in_tree[to] = true;
        edges[from].push(to);
        edges[to].push(from);
    }

    let start = farthest_node(&centers, &edges, 0).0;
    let (_, path) = farthest_node(&centers, &edges, start);
    path.into_iter().map(|index| centers[index]).collect()
}

/// Weighted-farthest node from `from` in the tree, with the path to it.
fn farthest_node(centers: &[Vec3], edges: &[Vec<usize>], from: usize) -> (usize, Vec<usize>) {
    let mut best = (from, vec![from]);
    let mut best_distance = 0.0;
    let mut stack = vec![(from, from, 0.0, vec![from])];
    while let Some((node, parent, distance, path)) = stack.pop() {
        if distance > best_distance {
            best_distance = distance;
            best = (node, path.clone());
        }
        for &next in &edges[node] {
            if next == parent {
                continue;
            }
            let mut next_path = path.clone();
            next_path.push(next);
            let step = centers[node].distance(centers[next]);
            stack.push((next, node, distance + step, next_path));
        }
    }
    best
}

/// Chaikin smoothing on the sphere: lerped points renormalized.
fn smooth_polyline(points: &[Vec3], iterations: usize) -> Vec<Vec3> {
    let mut points = points.to_vec();
    for _ in 0..iterations {
        if points.len() < 3 {
            return points;
        }
        let mut smoothed = vec![points[0]];
        for pair in points.windows(2) {
            smoothed.push(pair[0].lerp(pair[1], 0.25).normalize());
            smoothed.push(pair[0].lerp(pair[1], 0.75).normalize());
        }
        smoothed.push(*points.last().unwrap());
        points = smoothed;
    }
    points
}

/// Resamples a unit-direction polyline at `spacing` (radians ≈ chord units).
fn resample_polyline(points: &[Vec3], spacing: f32) -> Vec<Vec3> {
    let mut samples = vec![points[0]];
    if points.len() == 1 {
        return samples;
    }
    let mut carry = 0.0;
    for pair in points.windows(2) {
        let length = pair[0].distance(pair[1]);
        let mut offset = spacing - carry;
        while offset < length {
            samples.push(pair[0].lerp(pair[1], offset / length).normalize());
            offset += spacing;
        }
        carry = length - (offset - spacing);
    }
    samples.push(*points.last().unwrap());
    samples
}

/// Uniform hash grid over 3D line segments for cheap "is this point within
/// `reach` of any segment" queries — river corridors today, roads later.
pub struct SegmentGrid {
    cell: f32,
    reach: f32,
    buckets: HashMap<(i32, i32, i32), Vec<(Vec3, Vec3)>>,
}

impl SegmentGrid {
    pub fn new(cell: f32, reach: f32) -> Self {
        Self {
            cell,
            reach,
            buckets: HashMap::new(),
        }
    }

    fn bucket(&self, value: f32) -> i32 {
        (value / self.cell).floor() as i32
    }

    pub fn insert(&mut self, a: Vec3, b: Vec3) {
        let min = a.min(b) - self.reach;
        let max = a.max(b) + self.reach;
        for bx in self.bucket(min.x)..=self.bucket(max.x) {
            for by in self.bucket(min.y)..=self.bucket(max.y) {
                for bz in self.bucket(min.z)..=self.bucket(max.z) {
                    self.buckets.entry((bx, by, bz)).or_default().push((a, b));
                }
            }
        }
    }

    /// True when `point` lies within `reach` of any inserted segment.
    pub fn is_within_reach(&self, point: Vec3) -> bool {
        let key = (
            self.bucket(point.x),
            self.bucket(point.y),
            self.bucket(point.z),
        );
        let Some(segments) = self.buckets.get(&key) else {
            return false;
        };
        let reach_squared = self.reach * self.reach;
        segments
            .iter()
            .any(|&(a, b)| segment_distance_squared(point, a, b) <= reach_squared)
    }
}

fn segment_distance_squared(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let length_squared = ab.length_squared();
    if length_squared < 1e-6 {
        return point.distance_squared(a);
    }
    let t = ((point - a).dot(ab) / length_squared).clamp(0.0, 1.0);
    point.distance_squared(a + ab * t)
}

pub(crate) fn build_river_corridors(map: &MapData, radius: f32) -> SegmentGrid {
    let mut grid = SegmentGrid::new(SEGMENT_GRID_CELL, TREE_RIVER_MARGIN);
    for river in &map.rivers.rivers {
        let points: Vec<Vec3> = river
            .path
            .iter()
            .map(|&corner| corner_position(map, corner, radius))
            .collect();
        for pair in points.windows(2) {
            grid.insert(pair[0], pair[1]);
        }
    }
    grid
}

fn is_forest(map: &MapData, cell: CellId) -> bool {
    let tile = map.get(cell);
    tile.forest && tile.sea_level == SeaLevel::None && tile.land_form != LandForm::Mountains
}

/// Smooth fields around a point: Gaussian-weighted forestness plus the
/// signed shoreline distance (nearest water minus nearest land, in cell
/// spacings), both over the cell and its neighbours — the CPU analog of the
/// terrain shader's blend.
fn local_fields(map: &MapData, cell: CellId, direction: Vec3, radius: f32) -> (f32, f32) {
    let mut forest_weight = 0.0;
    let mut total_weight = 0.0;
    let mut d_land = f32::MAX;
    let mut d_water = f32::MAX;
    let mut consider = |candidate: CellId| {
        let center = Vec3::from(map.grid.centers[candidate.0 as usize]);
        let distance = (direction - center).length() * radius / CELL_SPACING;
        let weight = (-FOREST_BLEND_SHARPNESS * distance * distance).exp();
        total_weight += weight;
        if is_forest(map, candidate) {
            forest_weight += weight;
        }
        if map.get(candidate).sea_level == SeaLevel::None {
            d_land = d_land.min(distance);
        } else {
            d_water = d_water.min(distance);
        }
    };
    consider(cell);
    for &neighbour in map.grid.neighbours(cell) {
        consider(neighbour);
    }
    let forestness = forest_weight / total_weight;
    let shore = if d_water == f32::MAX {
        f32::MAX
    } else {
        d_water - d_land
    };
    (forestness, shore)
}

/// Spherical cell area in steradians (corner fan, planar-triangle approx is
/// plenty for candidate counts).
fn cell_area(map: &MapData, cell: CellId) -> f32 {
    let center = Vec3::from(map.grid.centers[cell.0 as usize]);
    let corners = map.grid.corners_of(cell);
    (0..corners.len())
        .map(|i| {
            let a = Vec3::from(map.grid.corners[corners[i].0 as usize]);
            let b = Vec3::from(map.grid.corners[corners[(i + 1) % corners.len()].0 as usize]);
            (a - center).cross(b - center).length() / 2.0
        })
        .sum()
}

/// The trees of one cell: a seeded scatter of area-uniform samples inside the
/// cell's corner fan, kept with probability equal to the local forestness
/// field so density ramps smoothly across cell boundaries.
pub(crate) fn collect_cell_trees(
    map: &MapData,
    rivers: &SegmentGrid,
    cell: CellId,
    radius: f32,
    instances: &mut Vec<DecorInstance>,
) {
    let tile = map.get(cell);
    if tile.sea_level != SeaLevel::None || tile.land_form == LandForm::Mountains {
        return;
    }
    // Skip interior non-forest cells early; boundary cells still get samples
    // from their forest neighbours' field.
    if !tile.forest && !map.grid.neighbours(cell).iter().any(|&n| is_forest(map, n)) {
        return;
    }

    let mut rng = seeded_rng(("trees", cell.0));
    let world_area = cell_area(map, cell) * radius * radius;
    let expected = world_area / TREE_AREA;
    let mut count = expected.floor() as u32;
    if rng.random::<f32>() < expected.fract() {
        count += 1;
    }

    let center = Vec3::from(map.grid.centers[cell.0 as usize]);
    let corners: Vec<Vec3> = map
        .grid
        .corners_of(cell)
        .iter()
        .map(|&corner| Vec3::from(map.grid.corners[corner.0 as usize]))
        .collect();
    let fan_areas: Vec<f32> = (0..corners.len())
        .map(|i| {
            let a = corners[i];
            let b = corners[(i + 1) % corners.len()];
            (a - center).cross(b - center).length()
        })
        .collect();
    let total_area: f32 = fan_areas.iter().sum();

    for _ in 0..count {
        // Pick a fan triangle proportionally to area, then a uniform point.
        let mut pick = rng.random::<f32>() * total_area;
        let mut triangle = 0;
        while triangle + 1 < fan_areas.len() && pick > fan_areas[triangle] {
            pick -= fan_areas[triangle];
            triangle += 1;
        }
        let a = corners[triangle];
        let b = corners[(triangle + 1) % corners.len()];
        let (mut u, mut v) = (rng.random::<f32>(), rng.random::<f32>());
        if u + v > 1.0 {
            u = 1.0 - u;
            v = 1.0 - v;
        }
        let direction = (center + (a - center) * u + (b - center) * v).normalize();
        // Consume the whole per-sample randomness budget before any rejects,
        // so instance streams stay aligned per cell whatever the fields say.
        let keep = rng.random::<f32>();
        let width = TREE_WIDTH * size_variation(&mut rng);
        let flip_x = rng.random::<bool>();

        let (forestness, shore) = local_fields(map, cell, direction, radius);
        if keep >= forestness || shore < TREE_COAST_MARGIN {
            continue;
        }
        let base = direction * radius;
        if rivers.is_within_reach(base) {
            continue;
        }
        let layer = if tile.climate == Climate::Tropical {
            DecorLayer::TreeTropical
        } else {
            DecorLayer::TreeTemperate
        };
        instances.push(DecorInstance {
            base,
            width,
            layer,
            flip_x,
            cell,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::SphereGrid;

    fn forest_map() -> (MapData, f32) {
        let mut map = MapData::new(SphereGrid::build(500, 5));
        for cell in map.grid.cells() {
            let center = map.grid.centers[cell.0 as usize];
            let tile = map.get_mut(cell);
            if center[0] < 0.6 {
                tile.sea_level = SeaLevel::None;
            }
            if center[2] > 0.2 && center[0] < 0.3 {
                tile.forest = true;
            }
            if center[1] > 0.7 {
                tile.land_form = LandForm::Mountains;
            }
        }
        (map, crate::globe::globe_radius(500))
    }

    #[test]
    fn tree_scatter_is_deterministic_and_forest_bound() {
        let (map, radius) = forest_map();
        let rivers = SegmentGrid::new(SEGMENT_GRID_CELL, TREE_RIVER_MARGIN);
        let mut all = Vec::new();
        for cell in map.grid.cells() {
            collect_cell_trees(&map, &rivers, cell, radius, &mut all);
        }
        assert!(all.len() > 100, "expected a real forest, got {}", all.len());

        let mut again = Vec::new();
        for cell in map.grid.cells() {
            collect_cell_trees(&map, &rivers, cell, radius, &mut again);
        }
        assert_eq!(all, again);

        for instance in &all {
            let tile = map.get(instance.cell);
            assert_eq!(tile.sea_level, SeaLevel::None);
            assert_ne!(tile.land_form, LandForm::Mountains);
        }
    }

    #[test]
    fn editing_one_cell_leaves_other_cells_trees_identical() {
        let (mut map, radius) = forest_map();
        let rivers = SegmentGrid::new(SEGMENT_GRID_CELL, TREE_RIVER_MARGIN);
        let edited = map
            .grid
            .cells()
            .find(|&cell| map.get(cell).forest)
            .unwrap();

        let collect = |map: &MapData, cell: CellId| {
            let mut instances = Vec::new();
            collect_cell_trees(map, &rivers, cell, radius, &mut instances);
            instances
        };
        let before: Vec<Vec<DecorInstance>> =
            map.grid.cells().map(|cell| collect(&map, cell)).collect();
        map.get_mut(edited).forest = false;
        let unaffected = {
            let region = map.grid.cells_within(edited, 1);
            move |cell: CellId| region.binary_search(&cell).is_err()
        };
        for cell in map.grid.cells() {
            if unaffected(cell) {
                assert_eq!(
                    collect(&map, cell),
                    before[cell.0 as usize],
                    "cell {cell:?} changed"
                );
            }
        }
    }

    #[test]
    fn mountains_cover_components_deterministically() {
        let (map, radius) = forest_map();
        let mut a = Vec::new();
        collect_mountains(&map, radius, &mut a);
        let mut b = Vec::new();
        collect_mountains(&map, radius, &mut b);
        assert!(!a.is_empty());
        assert_eq!(a, b);
        for instance in &a {
            assert!((instance.base.length() - radius).abs() < radius * 0.01);
        }
    }

    #[test]
    fn segment_grid_measures_reach_to_segments() {
        let mut grid = SegmentGrid::new(100.0, 40.0);
        grid.insert(Vec3::new(0.0, 0.0, 0.0), Vec3::new(300.0, 0.0, 0.0));

        assert!(grid.is_within_reach(Vec3::new(150.0, 30.0, 0.0)));
        assert!(!grid.is_within_reach(Vec3::new(150.0, 70.0, 0.0)));
        assert!(grid.is_within_reach(Vec3::new(-30.0, 0.0, 0.0)));
        assert!(!grid.is_within_reach(Vec3::new(-70.0, 0.0, 0.0)));
        assert!(grid.is_within_reach(Vec3::new(290.0, -20.0, 0.0)));
        assert!(!grid.is_within_reach(Vec3::new(600.0, 0.0, 0.0)));
    }
}
