//! The world map: a spherical cell grid plus per-cell terrain, per-edge
//! river flags, and river path descriptions.

use serde::{Deserialize, Serialize};

use crate::grid::{CellId, EdgeId, SphereGrid};
use crate::river::RiverData;
use crate::tile::TileData;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapData {
    pub grid: SphereGrid,
    /// Terrain per `CellId`.
    pub tiles: Vec<TileData>,
    /// River presence per `EdgeId` — the single gameplay source of truth.
    pub river_edges: Vec<bool>,
    pub rivers: RiverData,
}

impl MapData {
    pub fn new(grid: SphereGrid) -> Self {
        let cells = grid.cell_count as usize;
        let edges = grid.edge_count() as usize;
        Self {
            grid,
            tiles: vec![TileData::default(); cells],
            river_edges: vec![false; edges],
            rivers: RiverData::default(),
        }
    }

    pub fn get(&self, cell: CellId) -> &TileData {
        &self.tiles[cell.0 as usize]
    }

    pub fn get_mut(&mut self, cell: CellId) -> &mut TileData {
        &mut self.tiles[cell.0 as usize]
    }

    pub fn has_river(&self, edge: EdgeId) -> bool {
        self.river_edges[edge.0 as usize]
    }

    /// Whether any of the cell's boundary edges carries a river.
    pub fn cell_touches_river(&self, cell: CellId) -> bool {
        self.grid
            .edges_of(cell)
            .iter()
            .any(|&edge| self.river_edges[edge.0 as usize])
    }
}
