use serde::{Deserialize, Serialize};

use crate::river::RiverData;
use crate::tile::{TileData, TileDirection};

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
}
