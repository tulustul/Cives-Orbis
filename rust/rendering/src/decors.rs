use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use bevy::prelude::*;
use bevy::sprite::Anchor;
use data::{Climate, LandForm, MapData, SeaLevel};
use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use crate::layout::{
    HEX_SIZE, corner_position, map_bounds, shore_distance, tile_blend, tile_center, world_to_tile,
};
use crate::rivers::corner_jitter;
use crate::{MapEdited, WorldMap};

const DECOR_Z_BASE: f32 = 10.0;
const Y_SORT_FACTOR: f32 = 1e-4;

const MOUNTAIN_TEXTURE: &str = "textures/decors/mountain.ktx2";
const TREE_TEMPERATE_TEXTURE: &str = "textures/decors/tree-temperate-1.ktx2";
const TREE_TROPICAL_TEXTURE: &str = "textures/decors/tree-tropical-4.ktx2";
// Display proportions of the original art; the ktx2s are stretched to
// power-of-two and rendered through custom_size, so these still apply.
const MOUNTAIN_ASPECT: f32 = 195.0 / 256.0;
const TREE_ASPECT: f32 = 212.0 / 226.0;

const RIDGE_SPRITE_WIDTH: f32 = 1.5 * HEX_SIZE;
const RIDGE_SPRITE_SPACING: f32 = 0.5 * HEX_SIZE;
const RIDGE_JITTER: f32 = 0.2 * HEX_SIZE;
/// Off-ridge filler peaks, one per component tile.
const FILLER_SPRITE_WIDTH: f32 = 1.0 * HEX_SIZE;
const FILLER_JITTER: f32 = 0.3 * HEX_SIZE;
const SIZE_VARIATION: f32 = 0.2;
const CHAIKIN_ITERATIONS: usize = 2;

const TREE_WIDTH: f32 = 0.35 * HEX_SIZE;
/// World spacing of the tree candidate grid (~30 trees per full-density hex).
const TREE_GRID_SPACING: f32 = 42.0;
const TREE_GRID_JITTER: f32 = 0.45;
/// Trees keep off the beach band (hex radii; the beach fades out at 0.45).
const TREE_COAST_MARGIN: f32 = 0.5;
/// Rivers (and later roads) carve a tree-free corridor this wide (world units
/// from the centerline).
const TREE_RIVER_MARGIN: f32 = 60.0;
const SEGMENT_GRID_CELL: f32 = 256.0;

/// After the last map edit, decors wait this long before respawning, so a
/// drag-paint stroke triggers one rebuild instead of one per stamp.
const RESPAWN_DEBOUNCE_SECS: f32 = 0.25;

/// Marks every decor sprite so edits can despawn and rebuild them all.
#[derive(Component)]
pub struct Decor;

#[derive(Resource, Default)]
pub struct DecorsDirty {
    dirty: bool,
    last_edit_secs: f32,
}

fn decor_z(base_y: f32) -> f32 {
    DECOR_Z_BASE - base_y * Y_SORT_FACTOR
}

pub fn spawn_decors(mut commands: Commands, map: Res<WorldMap>, asset_server: Res<AssetServer>) {
    spawn_all(&mut commands, &map.0, &asset_server);
}

fn spawn_all(commands: &mut Commands, map: &MapData, asset_server: &AssetServer) {
    let mountain = asset_server.load(MOUNTAIN_TEXTURE);
    let tree_temperate = asset_server.load(TREE_TEMPERATE_TEXTURE);
    let tree_tropical = asset_server.load(TREE_TROPICAL_TEXTURE);
    spawn_mountains(commands, map, &mountain);
    spawn_forests(commands, map, &tree_temperate, &tree_tropical);
}

/// Debounced full decor rebuild after map edits. Placement is deterministic
/// (seeded per component / grid cell), so unchanged tiles get identical decors.
pub fn respawn_decors_on_edit(
    mut commands: Commands,
    mut edits: MessageReader<MapEdited>,
    mut state: ResMut<DecorsDirty>,
    time: Res<Time>,
    decors: Query<Entity, With<Decor>>,
    map: Res<WorldMap>,
    asset_server: Res<AssetServer>,
) {
    if !edits.is_empty() {
        edits.clear();
        state.dirty = true;
        state.last_edit_secs = time.elapsed_secs();
    }
    if !state.dirty || time.elapsed_secs() - state.last_edit_secs < RESPAWN_DEBOUNCE_SECS {
        return;
    }
    state.dirty = false;
    for entity in &decors {
        commands.entity(entity).despawn();
    }
    spawn_all(&mut commands, &map.0, &asset_server);
}

fn seeded_rng(key: impl Hash) -> Pcg64Mcg {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    Pcg64Mcg::seed_from_u64(hasher.finish())
}

fn spawn_sprite(
    commands: &mut Commands,
    image: &Handle<Image>,
    base: Vec2,
    width: f32,
    aspect: f32,
    flip_x: bool,
) {
    commands.spawn((
        Decor,
        Sprite {
            image: image.clone(),
            custom_size: Some(Vec2::new(width, width * aspect)),
            flip_x,
            ..default()
        },
        Anchor::BOTTOM_CENTER,
        Transform::from_translation(base.extend(decor_z(base.y))),
    ));
}

fn spawn_mountains(commands: &mut Commands, map: &MapData, image: &Handle<Image>) {
    for component in mountain_components(map) {
        let mut rng = seeded_rng(component[0]);
        let ridge = smooth_polyline(&longest_tree_path(&component), CHAIKIN_ITERATIONS);

        for point in resample_polyline(&ridge, RIDGE_SPRITE_SPACING) {
            let jitter = Vec2::new(
                rng.random_range(-RIDGE_JITTER..=RIDGE_JITTER),
                rng.random_range(-RIDGE_JITTER..=RIDGE_JITTER),
            );
            let width = RIDGE_SPRITE_WIDTH * size_variation(&mut rng);
            spawn_sprite(commands, image, point + jitter, width, MOUNTAIN_ASPECT, rng.random());
        }

        for &(x, y) in &component {
            let jitter = Vec2::new(
                rng.random_range(-FILLER_JITTER..=FILLER_JITTER),
                rng.random_range(-FILLER_JITTER..=FILLER_JITTER),
            );
            let width = FILLER_SPRITE_WIDTH * size_variation(&mut rng);
            let base = tile_center(x, y) + jitter;
            spawn_sprite(commands, image, base, width, MOUNTAIN_ASPECT, rng.random());
        }
    }
}

fn size_variation(rng: &mut Pcg64Mcg) -> f32 {
    1.0 + rng.random_range(-SIZE_VARIATION..=SIZE_VARIATION)
}

fn mountain_components(map: &MapData) -> Vec<Vec<(u32, u32)>> {
    let mut visited: HashSet<(u32, u32)> = HashSet::new();
    let mut components = Vec::new();
    for (x, y) in map.coords() {
        if map.get(x, y).land_form != LandForm::Mountains || visited.contains(&(x, y)) {
            continue;
        }
        let mut component = vec![(x, y)];
        visited.insert((x, y));
        let mut queue = vec![(x, y)];
        while let Some(tile) = queue.pop() {
            for neighbour in map.neighbours(tile.0, tile.1) {
                if map.get(neighbour.0, neighbour.1).land_form != LandForm::Mountains {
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
/// line the peaks follow.
fn longest_tree_path(component: &[(u32, u32)]) -> Vec<Vec2> {
    let centers: Vec<Vec2> = component
        .iter()
        .map(|&(x, y)| tile_center(x, y))
        .collect();
    if centers.len() == 1 {
        return centers;
    }

    // Prim MST on tile centers; components are small so O(n²) is fine.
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
fn farthest_node(centers: &[Vec2], edges: &[Vec<usize>], from: usize) -> (usize, Vec<usize>) {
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

fn smooth_polyline(points: &[Vec2], iterations: usize) -> Vec<Vec2> {
    let mut points = points.to_vec();
    for _ in 0..iterations {
        if points.len() < 3 {
            return points;
        }
        let mut smoothed = vec![points[0]];
        for pair in points.windows(2) {
            smoothed.push(pair[0].lerp(pair[1], 0.25));
            smoothed.push(pair[0].lerp(pair[1], 0.75));
        }
        smoothed.push(*points.last().unwrap());
        points = smoothed;
    }
    points
}

fn resample_polyline(points: &[Vec2], spacing: f32) -> Vec<Vec2> {
    let mut samples = vec![points[0]];
    if points.len() == 1 {
        return samples;
    }
    let mut carry = 0.0;
    for pair in points.windows(2) {
        let length = pair[0].distance(pair[1]);
        let mut offset = spacing - carry;
        while offset < length {
            samples.push(pair[0].lerp(pair[1], offset / length));
            offset += spacing;
        }
        carry = length - (offset - spacing);
    }
    samples.push(*points.last().unwrap());
    samples
}

/// Uniform hash grid over line segments for cheap "is this point within
/// `reach` of any segment" queries — river corridors today, roads later.
pub struct SegmentGrid {
    cell: f32,
    reach: f32,
    buckets: HashMap<(i32, i32), Vec<(Vec2, Vec2)>>,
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

    pub fn insert(&mut self, a: Vec2, b: Vec2) {
        let min = a.min(b) - self.reach;
        let max = a.max(b) + self.reach;
        for bx in self.bucket(min.x)..=self.bucket(max.x) {
            for by in self.bucket(min.y)..=self.bucket(max.y) {
                self.buckets.entry((bx, by)).or_default().push((a, b));
            }
        }
    }

    /// True when `point` lies within `reach` of any inserted segment.
    pub fn is_within_reach(&self, point: Vec2) -> bool {
        let key = (self.bucket(point.x), self.bucket(point.y));
        let Some(segments) = self.buckets.get(&key) else {
            return false;
        };
        let reach_squared = self.reach * self.reach;
        segments
            .iter()
            .any(|&(a, b)| segment_distance_squared(point, a, b) <= reach_squared)
    }
}

fn segment_distance_squared(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let length_squared = ab.length_squared();
    if length_squared < 1e-6 {
        return point.distance_squared(a);
    }
    let t = ((point - a).dot(ab) / length_squared).clamp(0.0, 1.0);
    point.distance_squared(a + ab * t)
}

fn build_river_corridors(map: &MapData) -> SegmentGrid {
    let mut grid = SegmentGrid::new(SEGMENT_GRID_CELL, TREE_RIVER_MARGIN);
    for river in &map.rivers.rivers {
        let points: Vec<Vec2> = river
            .path
            .iter()
            .map(|&corner| corner_position(corner) + corner_jitter(corner))
            .collect();
        for pair in points.windows(2) {
            grid.insert(pair[0], pair[1]);
        }
    }
    grid
}

fn is_forest(map: &MapData, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= map.width as i32 || y >= map.height as i32 {
        return false;
    }
    let tile = map.get(x as u32, y as u32);
    tile.forest && tile.sea_level == SeaLevel::None && tile.land_form != LandForm::Mountains
}

/// Trees come from a world-anchored jittered grid; each candidate spawns with
/// probability equal to the barycentric interpolation of "forestness" between
/// the three surrounding tile centers, so density ramps linearly across tile
/// boundaries instead of cutting off at hex edges.
fn spawn_forests(
    commands: &mut Commands,
    map: &MapData,
    temperate: &Handle<Image>,
    tropical: &Handle<Image>,
) {
    let rivers = build_river_corridors(map);
    let bounds = map_bounds(map);
    let min_gx = (bounds.min.x / TREE_GRID_SPACING).floor() as i32;
    let max_gx = (bounds.max.x / TREE_GRID_SPACING).ceil() as i32;
    let min_gy = (bounds.min.y / TREE_GRID_SPACING).floor() as i32;
    let max_gy = (bounds.max.y / TREE_GRID_SPACING).ceil() as i32;

    for gy in min_gy..=max_gy {
        for gx in min_gx..=max_gx {
            let mut rng = seeded_rng(("tree", gx, gy));
            let jitter = Vec2::new(
                rng.random_range(-TREE_GRID_JITTER..=TREE_GRID_JITTER),
                rng.random_range(-TREE_GRID_JITTER..=TREE_GRID_JITTER),
            ) * TREE_GRID_SPACING;
            let point = Vec2::new(gx as f32, gy as f32) * TREE_GRID_SPACING + jitter;

            let Some((x, y)) = world_to_tile(map, point) else {
                continue;
            };
            let tile = map.get(x, y);
            if tile.sea_level != SeaLevel::None || tile.land_form == LandForm::Mountains {
                continue;
            }
            let forestness: f32 = tile_blend(point)
                .into_iter()
                .map(|((tx, ty), weight)| {
                    if is_forest(map, tx, ty) { weight } else { 0.0 }
                })
                .sum();
            if rng.random::<f32>() >= forestness {
                continue;
            }
            if shore_distance(map, point) < TREE_COAST_MARGIN {
                continue;
            }
            if rivers.is_within_reach(point) {
                continue;
            }

            let image = if tile.climate == Climate::Tropical {
                tropical
            } else {
                temperate
            };
            let width = TREE_WIDTH * size_variation(&mut rng);
            spawn_sprite(commands, image, point, width, TREE_ASPECT, rng.random());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_grid_measures_reach_to_segments() {
        let mut grid = SegmentGrid::new(100.0, 40.0);
        grid.insert(Vec2::new(0.0, 0.0), Vec2::new(300.0, 0.0));

        assert!(grid.is_within_reach(Vec2::new(150.0, 30.0)));
        assert!(!grid.is_within_reach(Vec2::new(150.0, 70.0)));
        // Beyond an endpoint the distance is measured to the endpoint.
        assert!(grid.is_within_reach(Vec2::new(-30.0, 0.0)));
        assert!(!grid.is_within_reach(Vec2::new(-70.0, 0.0)));
        // Far end of a segment crossing several buckets.
        assert!(grid.is_within_reach(Vec2::new(290.0, -20.0)));
        assert!(!grid.is_within_reach(Vec2::new(600.0, 0.0)));
    }
}
