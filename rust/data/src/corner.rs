use serde::{Deserialize, Serialize};

use crate::tile::TileDirection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CornerSide {
    North,
    South,
}

/// Canonical id of a hex corner: every pointy-top corner is the north or
/// south corner of exactly one tile. Coordinates are signed because corners
/// on the map edge may be owned by tiles just outside the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CornerId {
    pub x: i32,
    pub y: i32,
    pub side: CornerSide,
}

impl CornerId {
    /// The three tiles (offset coords, possibly out of bounds) meeting at
    /// this corner.
    pub fn touching_tiles(&self) -> [(i32, i32); 3] {
        let odd = self.y & 1;
        let dy = match self.side {
            CornerSide::North => -1,
            CornerSide::South => 1,
        };
        [
            (self.x, self.y),
            (self.x - (1 - odd), self.y + dy),
            (self.x + odd, self.y + dy),
        ]
    }
}

fn north(x: i32, y: i32) -> CornerId {
    CornerId {
        x,
        y,
        side: CornerSide::North,
    }
}

fn south(x: i32, y: i32) -> CornerId {
    CornerId {
        x,
        y,
        side: CornerSide::South,
    }
}

/// Corners of tile (x,y)'s edge toward `direction`, ordered clockwise around
/// the tile (grid y down). This matches river flow order when the tile is
/// `pair[0]` in river building.
pub fn edge_corners(x: u32, y: u32, direction: TileDirection) -> [CornerId; 2] {
    let (x, y) = (x as i32, y as i32);
    let odd = y & 1;
    let upper_left = south(x - (1 - odd), y - 1);
    let upper_right = south(x + odd, y - 1);
    let lower_left = north(x - (1 - odd), y + 1);
    let lower_right = north(x + odd, y + 1);
    match direction {
        TileDirection::NW => [upper_left, north(x, y)],
        TileDirection::NE => [north(x, y), upper_right],
        TileDirection::E => [upper_right, lower_right],
        TileDirection::SE => [lower_right, south(x, y)],
        TileDirection::SW => [south(x, y), lower_left],
        TileDirection::W => [lower_left, upper_left],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCKWISE: [TileDirection; 6] = [
        TileDirection::NW,
        TileDirection::NE,
        TileDirection::E,
        TileDirection::SE,
        TileDirection::SW,
        TileDirection::W,
    ];

    fn tile_corners(x: u32, y: u32) -> Vec<CornerId> {
        CLOCKWISE
            .iter()
            .map(|&dir| edge_corners(x, y, dir)[0])
            .collect()
    }

    #[test]
    fn shared_corner_has_one_canonical_id() {
        // S corner of (2,1) is also the upper-right corner of (2,2)
        // and the upper-left corner of (3,2).
        let canonical = CornerId {
            x: 2,
            y: 1,
            side: CornerSide::South,
        };
        // upper-right of (2,2) = edge_corners(2, 2, NE)[1]
        assert_eq!(edge_corners(2, 2, TileDirection::NE)[1], canonical);
        // upper-left of (3,2) = edge_corners(3, 2, NW)[0]
        assert_eq!(edge_corners(3, 2, TileDirection::NW)[0], canonical);
        // S corner of (2,1) itself = edge_corners(2, 1, SE)[1]
        assert_eq!(edge_corners(2, 1, TileDirection::SE)[1], canonical);
    }

    #[test]
    fn edges_form_closed_clockwise_loop() {
        for (x, y) in [(0, 0), (3, 2), (4, 5), (7, 1)] {
            let edges: Vec<[CornerId; 2]> = CLOCKWISE
                .iter()
                .map(|&dir| edge_corners(x, y, dir))
                .collect();
            for i in 0..6 {
                let next = &edges[(i + 1) % 6];
                assert_eq!(edges[i][1], next[0], "tile ({x},{y}) edge {i}");
            }
            let corners = tile_corners(x, y);
            let unique: std::collections::HashSet<_> = corners.iter().collect();
            assert_eq!(unique.len(), 6, "tile ({x},{y}) has 6 distinct corners");
        }
    }

    #[test]
    fn neighbours_agree_on_shared_edge() {
        let map = crate::MapData::new(10, 10);
        for (x, y) in [(4, 4), (4, 5), (3, 2)] {
            for dir in TileDirection::ALL {
                let Some((nx, ny)) = map.tile_in_direction(x, y, dir) else {
                    continue;
                };
                let ours = edge_corners(x, y, dir);
                let theirs = edge_corners(nx, ny, dir.opposite());
                assert_eq!(ours, [theirs[1], theirs[0]], "({x},{y}) {dir:?}");
            }
        }
    }

    #[test]
    fn touching_tiles_report_the_corner_back() {
        for corner in tile_corners(4, 4).into_iter().chain(tile_corners(4, 5)) {
            let touching = corner.touching_tiles();
            let unique: std::collections::HashSet<_> = touching.iter().collect();
            assert_eq!(unique.len(), 3, "{corner:?} touches 3 distinct tiles");
            for (tx, ty) in touching {
                if tx < 0 || ty < 0 {
                    continue;
                }
                let corners = tile_corners(tx as u32, ty as u32);
                assert!(
                    corners.contains(&corner),
                    "tile ({tx},{ty}) should have corner {corner:?}"
                );
            }
        }
    }
}
