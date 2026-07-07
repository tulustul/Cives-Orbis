use serde::{Deserialize, Serialize};

use crate::river::RiverData;
use crate::tile::{TileData, TileDirection};

/// Hex-grid distance between two odd-r offset tiles.
pub fn hex_distance(a: (u32, u32), b: (u32, u32)) -> u32 {
    // Odd-r offset -> axial (the same conversion as `tiles_in_range`).
    let axial = |(x, y): (u32, u32)| {
        let (x, y) = (x as i64, y as i64);
        (x - (y - (y & 1)) / 2, y)
    };
    let (aq, ar) = axial(a);
    let (bq, br) = axial(b);
    let (dq, dr) = (aq - bq, ar - br);
    dq.abs().max(dr.abs()).max((dq + dr).abs()) as u32
}

/// A hex map in odd-r offset coordinates (pointy-top, odd rows shifted +½),
/// stored x-major: `index = x * height + y`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapData {
    pub width: u32,
    pub height: u32,
    pub tiles: Vec<TileData>,
    pub rivers: RiverData,
}

impl MapData {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            tiles: vec![TileData::default(); (width * height) as usize],
            rivers: RiverData::default(),
        }
    }

    pub fn index(&self, x: u32, y: u32) -> usize {
        (x * self.height + y) as usize
    }

    pub fn get(&self, x: u32, y: u32) -> &TileData {
        &self.tiles[(x * self.height + y) as usize]
    }

    pub fn get_mut(&mut self, x: u32, y: u32) -> &mut TileData {
        &mut self.tiles[(x * self.height + y) as usize]
    }

    pub fn tile_in_direction(
        &self,
        x: u32,
        y: u32,
        direction: TileDirection,
    ) -> Option<(u32, u32)> {
        let odd = y % 2 == 1;
        match direction {
            TileDirection::NW => {
                if (!odd && x == 0) || y == 0 {
                    return None;
                }
                Some((if odd { x } else { x - 1 }, y - 1))
            }
            TileDirection::NE => {
                if (odd && x == self.width - 1) || y == 0 {
                    return None;
                }
                Some((if odd { x + 1 } else { x }, y - 1))
            }
            TileDirection::E => {
                if x == self.width - 1 {
                    return None;
                }
                Some((x + 1, y))
            }
            TileDirection::SE => {
                if (odd && x == self.width - 1) || y == self.height - 1 {
                    return None;
                }
                Some((if odd { x + 1 } else { x }, y + 1))
            }
            TileDirection::SW => {
                if (!odd && x == 0) || y == self.height - 1 {
                    return None;
                }
                Some((if odd { x } else { x - 1 }, y + 1))
            }
            TileDirection::W => {
                if x == 0 {
                    return None;
                }
                Some((x - 1, y))
            }
        }
    }

    pub fn neighbours(&self, x: u32, y: u32) -> impl Iterator<Item = (u32, u32)> + '_ {
        TileDirection::ALL
            .into_iter()
            .filter_map(move |dir| self.tile_in_direction(x, y, dir))
    }

    pub fn direction_to(&self, from: (u32, u32), to: (u32, u32)) -> Option<TileDirection> {
        TileDirection::ALL
            .into_iter()
            .find(|&dir| self.tile_in_direction(from.0, from.1, dir) == Some(to))
    }

    pub fn coords(&self) -> impl Iterator<Item = (u32, u32)> + use<> {
        let (width, height) = (self.width, self.height);
        (0..width).flat_map(move |x| (0..height).map(move |y| (x, y)))
    }

    /// All tiles within `range` hex steps of (x, y), including the tile itself,
    /// clipped to the map bounds.
    pub fn tiles_in_range(&self, x: u32, y: u32, range: u32) -> Vec<(u32, u32)> {
        let range = range as i32;
        let (cx, cy) = (x as i32, y as i32);
        // Odd-r offset -> axial.
        let cq = cx - (cy - (cy & 1)) / 2;
        let cr = cy;
        let mut tiles = Vec::new();
        for dq in -range..=range {
            for dr in (-range).max(-dq - range)..=range.min(-dq + range) {
                let (q, r) = (cq + dq, cr + dr);
                // Axial -> odd-r offset.
                let (tx, ty) = (q + (r - (r & 1)) / 2, r);
                if tx >= 0 && ty >= 0 && (tx as u32) < self.width && (ty as u32) < self.height {
                    tiles.push((tx as u32, ty as u32));
                }
            }
        }
        tiles
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn as_set(tiles: Vec<(u32, u32)>) -> HashSet<(u32, u32)> {
        let set: HashSet<_> = tiles.iter().copied().collect();
        assert_eq!(set.len(), tiles.len(), "duplicate tiles in range");
        set
    }

    #[test]
    fn hex_distance_to_self_is_zero() {
        assert_eq!(hex_distance((4, 5), (4, 5)), 0);
    }

    #[test]
    fn hex_distance_to_all_neighbours_is_one() {
        let map = MapData::new(10, 10);
        for center in [(4, 4), (4, 5)] {
            for neighbour in map.neighbours(center.0, center.1) {
                assert_eq!(hex_distance(center, neighbour), 1, "{center:?} -> {neighbour:?}");
                assert_eq!(hex_distance(neighbour, center), 1, "{neighbour:?} -> {center:?}");
            }
        }
    }

    #[test]
    fn hex_distance_matches_ring_radius() {
        let map = MapData::new(30, 30);
        for range in 1..4u32 {
            for tile in map.tiles_in_range(15, 15, range) {
                assert!(hex_distance((15, 15), tile) <= range);
            }
            let on_ring = map
                .tiles_in_range(15, 15, range)
                .into_iter()
                .filter(|&tile| hex_distance((15, 15), tile) == range)
                .count() as u32;
            assert_eq!(on_ring, 6 * range, "range {range}");
        }
    }

    #[test]
    fn range_zero_is_the_tile_itself() {
        let map = MapData::new(10, 10);
        assert_eq!(map.tiles_in_range(4, 5, 0), vec![(4, 5)]);
    }

    #[test]
    fn range_one_matches_neighbours_for_both_row_parities() {
        let map = MapData::new(10, 10);
        for center in [(4, 4), (4, 5)] {
            let mut expected: HashSet<_> = map.neighbours(center.0, center.1).collect();
            expected.insert(center);
            assert_eq!(
                as_set(map.tiles_in_range(center.0, center.1, 1)),
                expected,
                "center {center:?}"
            );
        }
    }

    #[test]
    fn interior_count_is_hex_number() {
        let map = MapData::new(30, 30);
        for range in 0..4u32 {
            let count = map.tiles_in_range(15, 15, range).len() as u32;
            assert_eq!(count, 1 + 3 * range * (range + 1), "range {range}");
        }
    }

    #[test]
    fn range_is_clipped_at_map_edges() {
        let map = MapData::new(10, 10);
        let tiles = as_set(map.tiles_in_range(0, 0, 2));
        assert!(tiles.len() < 19);
        assert!(tiles.contains(&(0, 0)));
        for &(x, y) in &tiles {
            assert!(x < map.width && y < map.height);
        }
    }
}
