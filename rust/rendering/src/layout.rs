use bevy::prelude::*;
use data::{CornerId, CornerSide, MapData};

/// Outer radius of a hex in world units; hex width is `SQRT3 * HEX_SIZE`.
pub const HEX_SIZE: f32 = 148.0;

pub const SQRT3: f32 = 1.732_050_8;

pub const ROW_STEP: f32 = 1.5 * HEX_SIZE;
const COL_STEP: f32 = SQRT3 * HEX_SIZE;

/// World position of a tile center. Odd-r offset, pointy-top; grid rows grow
/// toward world -Y.
pub fn tile_center(x: u32, y: u32) -> Vec2 {
    tile_center_signed(x as i32, y as i32)
}

fn tile_center_signed(x: i32, y: i32) -> Vec2 {
    let shift = 0.5 * (y & 1) as f32;
    Vec2::new(COL_STEP * (x as f32 + shift), -ROW_STEP * y as f32)
}

pub fn corner_position(corner: CornerId) -> Vec2 {
    let offset = match corner.side {
        CornerSide::North => HEX_SIZE,
        CornerSide::South => -HEX_SIZE,
    };
    tile_center_signed(corner.x, corner.y) + Vec2::new(0.0, offset)
}

const AXIAL_NEIGHBOURS: [IVec2; 6] = [
    IVec2::new(1, 0),
    IVec2::new(1, -1),
    IVec2::new(0, -1),
    IVec2::new(-1, 0),
    IVec2::new(-1, 1),
    IVec2::new(0, 1),
];

fn world_to_fract_axial(point: Vec2) -> Vec2 {
    let r = -point.y / ROW_STEP;
    let q = point.x / COL_STEP - r / 2.0;
    Vec2::new(q, r)
}

fn axial_center(axial: IVec2) -> Vec2 {
    Vec2::new(
        COL_STEP * (axial.x as f32 + axial.y as f32 / 2.0),
        -ROW_STEP * axial.y as f32,
    )
}

fn axial_round(frac: Vec2) -> IVec2 {
    let (x, z) = (frac.x, frac.y);
    let y = -x - z;
    let (mut rx, ry, mut rz) = (x.round(), y.round(), z.round());
    let (dx, dy, dz) = ((rx - x).abs(), (ry - y).abs(), (rz - z).abs());
    if dx > dy && dx > dz {
        rx = -ry - rz;
    } else if dy <= dz {
        rz = -rx - ry;
    }
    IVec2::new(rx as i32, rz as i32)
}

fn axial_to_offset(axial: IVec2) -> (i32, i32) {
    (axial.x + (axial.y - (axial.y & 1)) / 2, axial.y)
}

/// Tile (odd-r offset) containing the world point, if inside the map.
pub fn world_to_tile(map: &MapData, point: Vec2) -> Option<(u32, u32)> {
    let (x, y) = axial_to_offset(axial_round(world_to_fract_axial(point)));
    if x < 0 || y < 0 || x >= map.width as i32 || y >= map.height as i32 {
        return None;
    }
    Some((x as u32, y as u32))
}

/// Tile (odd-r offset) nearest the world point, clamped into a map of the
/// given tile dimensions — for bucketing points that may sit off-map (e.g.
/// jittered decor bases) to edge tiles.
pub fn world_to_tile_clamped(width: u32, height: u32, point: Vec2) -> (u32, u32) {
    let (x, y) = axial_to_offset(axial_round(world_to_fract_axial(point)));
    (
        x.clamp(0, width as i32 - 1) as u32,
        y.clamp(0, height as i32 - 1) as u32,
    )
}

/// The three hex centers whose triangle contains `point` — the containing hex
/// plus its two nearest neighbours — with the point's barycentric weight at
/// each, as (offset coords possibly out of bounds, weight). Weights are
/// non-negative and sum to 1: linear interpolation between tile centers.
pub fn tile_blend(point: Vec2) -> [((i32, i32), f32); 3] {
    let home = axial_round(world_to_fract_axial(point));
    let mut nearest = [home, home];
    let mut distances = [f32::MAX, f32::MAX];
    for delta in AXIAL_NEIGHBOURS {
        let candidate = home + delta;
        let distance = point.distance_squared(axial_center(candidate));
        if distance < distances[0] {
            nearest[1] = nearest[0];
            distances[1] = distances[0];
            nearest[0] = candidate;
            distances[0] = distance;
        } else if distance < distances[1] {
            nearest[1] = candidate;
            distances[1] = distance;
        }
    }

    let corners = [home, nearest[0], nearest[1]];
    let [a, b, c] = corners.map(axial_center);
    let (v0, v1, v2) = (b - a, c - a, point - a);
    let (d00, d01, d11) = (v0.dot(v0), v0.dot(v1), v1.dot(v1));
    let (d20, d21) = (v2.dot(v0), v2.dot(v1));
    let denom = d00 * d11 - d01 * d01;
    let v = ((d11 * d20 - d01 * d21) / denom).max(0.0);
    let w = ((d00 * d21 - d01 * d20) / denom).max(0.0);
    let u = (1.0 - v - w).max(0.0);
    let total = u + v + w;

    let weights = [u / total, v / total, w / total];
    [
        (axial_to_offset(corners[0]), weights[0]),
        (axial_to_offset(corners[1]), weights[1]),
        (axial_to_offset(corners[2]), weights[2]),
    ]
}

/// Saturation value of `shore_distance` when only one tile type is in range.
pub const SHORE_FAR: f32 = 100.0;

/// Signed shoreline distance at a world point, in hex radii: distance to the
/// nearest water hex center minus distance to the nearest land hex center
/// over the containing hex and its six neighbours (out-of-bounds clamps to
/// the edge tile, matching the terrain shader). Positive inland, negative in
/// water.
pub fn shore_distance(map: &MapData, point: Vec2) -> f32 {
    let home = axial_round(world_to_fract_axial(point));
    let mut d_land = f32::MAX;
    let mut d_water = f32::MAX;
    for axial in std::iter::once(home).chain(AXIAL_NEIGHBOURS.iter().map(|&d| home + d)) {
        let distance = point.distance(axial_center(axial));
        let (x, y) = axial_to_offset(axial);
        let x = x.clamp(0, map.width as i32 - 1) as u32;
        let y = y.clamp(0, map.height as i32 - 1) as u32;
        if map.get(x, y).sea_level != data::SeaLevel::None {
            d_water = d_water.min(distance);
        } else {
            d_land = d_land.min(distance);
        }
    }
    if d_water == f32::MAX {
        return SHORE_FAR;
    }
    if d_land == f32::MAX {
        return -SHORE_FAR;
    }
    (d_water - d_land) / HEX_SIZE
}

pub fn map_bounds(map: &MapData) -> Rect {
    let top_left = Vec2::new(-COL_STEP / 2.0, HEX_SIZE);
    let bottom_right = Vec2::new(
        COL_STEP * (map.width as f32 - 0.5) + COL_STEP / 2.0,
        -ROW_STEP * (map.height as f32 - 1.0) - HEX_SIZE,
    );
    Rect::from_corners(top_left, bottom_right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::{TileDirection, edge_corners};

    #[test]
    fn corners_are_equidistant_from_all_touching_tiles() {
        for (x, y) in [(0, 0), (3, 2), (4, 5), (2, 3)] {
            for direction in TileDirection::ALL {
                for corner in edge_corners(x, y, direction) {
                    for (tx, ty) in corner.touching_tiles() {
                        let center = tile_center_signed(tx, ty);
                        let distance = center.distance(corner_position(corner));
                        assert!(
                            (distance - HEX_SIZE).abs() < 0.001,
                            "corner {corner:?} tile ({tx},{ty}): {distance}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn world_to_tile_roundtrips_tile_centers() {
        let map = MapData::new(10, 10);
        for (x, y) in map.coords() {
            assert_eq!(world_to_tile(&map, tile_center(x, y)), Some((x, y)));
        }
        assert_eq!(
            world_to_tile(&map, tile_center(0, 0) - Vec2::new(COL_STEP, 0.0)),
            None
        );
    }

    #[test]
    fn world_to_tile_clamped_matches_on_map_and_clamps_off_map() {
        let map = MapData::new(10, 8);
        for (x, y) in map.coords() {
            assert_eq!(world_to_tile_clamped(10, 8, tile_center(x, y)), (x, y));
        }
        let far_left = tile_center(0, 3) - Vec2::new(5.0 * COL_STEP, 0.0);
        assert_eq!(world_to_tile_clamped(10, 8, far_left), (0, 3));
        let far_bottom_right = tile_center(9, 7) + Vec2::new(5.0 * COL_STEP, -5.0 * ROW_STEP);
        assert_eq!(world_to_tile_clamped(10, 8, far_bottom_right), (9, 7));
    }

    #[test]
    fn tile_blend_weights_are_barycentric() {
        let map = MapData::new(10, 10);
        // At a tile center the tile has full weight.
        let blend = tile_blend(tile_center(4, 5));
        let full = blend.iter().find(|(tile, _)| *tile == (4, 5)).unwrap();
        assert!((full.1 - 1.0).abs() < 0.001, "{blend:?}");

        // At the midpoint between two adjacent centers the pair splits evenly.
        let mid = (tile_center(4, 4) + tile_center(5, 4)) / 2.0;
        for ((x, y), weight) in tile_blend(mid) {
            if (x, y) == (4, 4) || (x, y) == (5, 4) {
                assert!((weight - 0.5).abs() < 0.001, "({x},{y}): {weight}");
            } else {
                assert!(weight.abs() < 0.001, "({x},{y}): {weight}");
            }
        }

        // Random points: non-negative weights summing to 1, dominated by the
        // containing tile.
        let mut rng_state = 1u32;
        for _ in 0..200 {
            rng_state = rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
            let fx = (rng_state >> 8) as f32 / (1 << 24) as f32;
            rng_state = rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
            let fy = (rng_state >> 8) as f32 / (1 << 24) as f32;
            let point = Vec2::new(fx * COL_STEP * 8.0, -fy * ROW_STEP * 8.0);

            let blend = tile_blend(point);
            let sum: f32 = blend.iter().map(|(_, w)| w).sum();
            assert!((sum - 1.0).abs() < 0.001, "{blend:?}");
            for (_, weight) in blend {
                assert!(weight >= 0.0, "{blend:?}");
            }
            let dominant = blend.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
            if let Some(containing) = world_to_tile(&map, point) {
                let containing = (containing.0 as i32, containing.1 as i32);
                assert_eq!(dominant, containing, "point {point:?}");
            }
        }
    }

    #[test]
    fn shore_distance_is_signed_and_saturates() {
        use data::SeaLevel;
        let mut map = MapData::new(8, 6);
        for (x, y) in map.coords() {
            map.get_mut(x, y).sea_level = if x == 7 {
                SeaLevel::Shallow
            } else {
                SeaLevel::None
            };
        }

        assert!(shore_distance(&map, tile_center(2, 3)) >= SHORE_FAR);
        assert!(shore_distance(&map, tile_center(7, 3)) < 0.0);
        let coastal = shore_distance(&map, tile_center(6, 3));
        assert!((coastal - SQRT3).abs() < 0.01, "{coastal}");
        let midpoint = (tile_center(6, 3) + tile_center(7, 3)) / 2.0;
        assert!(shore_distance(&map, midpoint).abs() < 0.01);
    }

    #[test]
    fn neighbouring_tile_centers_are_one_hex_width_apart() {
        let map = MapData::new(10, 10);
        for (x, y) in [(4, 4), (4, 5), (0, 0)] {
            for (nx, ny) in map.neighbours(x, y) {
                let distance = tile_center(x, y).distance(tile_center(nx, ny));
                assert!(
                    (distance - COL_STEP).abs() < 0.001,
                    "({x},{y}) -> ({nx},{ny}): {distance}"
                );
            }
        }
    }
}
