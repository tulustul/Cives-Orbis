//! Irregular spherical cell grid: relaxed-Voronoi cells on the unit sphere.
//! Cells, corners (Voronoi vertices, always valence 3) and edges are dense
//! `u32` ids into grid-owned arrays; per-cell lists are CSR-packed, CCW when
//! viewed from outside the sphere, and index-aligned: `neighbours(c)[i]`,
//! `edges_of(c)[i]` and the corner pair `(corners_of(c)[i],
//! corners_of(c)[(i+1) % degree])` all describe the same boundary edge.

mod builder;
mod spatial;
mod vec3;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CellId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CornerId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EdgeId(pub u32);

/// Voronoi cell tessellation of the unit sphere. Geometry is computed once by
/// [`SphereGrid::build`] (deterministic per `(cell_count, seed)`) and stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SphereGrid {
    pub cell_count: u32,
    /// Cell sites on the unit sphere, one per `CellId`.
    pub centers: Vec<[f32; 3]>,
    /// CSR offsets into `neighbors`/`cell_edges`/`cell_corners`, len `cell_count + 1`.
    neighbor_offsets: Vec<u32>,
    neighbors: Vec<CellId>,
    cell_edges: Vec<EdgeId>,
    cell_corners: Vec<CornerId>,
    /// Voronoi vertices on the unit sphere, one per `CornerId`.
    pub corners: Vec<[f32; 3]>,
    /// The 3 cells meeting at each corner, sorted ascending.
    pub corner_cells: Vec<[CellId; 3]>,
    /// The 3 corners connected to each corner, aligned with `corner_edges`.
    pub corner_adjacent: Vec<[CornerId; 3]>,
    pub corner_edges: Vec<[EdgeId; 3]>,
    /// The 2 cells separated by each edge, canonical `(min, max)`.
    pub edge_cells: Vec<[CellId; 2]>,
    /// The 2 corners joined by each edge.
    pub edge_corners: Vec<[CornerId; 2]>,
    /// Largest center-to-center arc of any edge; the A* heuristic divisor.
    pub max_edge_arc: f32,
    /// Coarse lat/long grid of greedy-search starting cells for `nearest_cell`.
    start_hints: Vec<CellId>,
}

impl SphereGrid {
    fn csr_range(&self, cell: CellId) -> std::ops::Range<usize> {
        let start = self.neighbor_offsets[cell.0 as usize] as usize;
        let end = self.neighbor_offsets[cell.0 as usize + 1] as usize;
        start..end
    }

    pub fn degree(&self, cell: CellId) -> usize {
        self.csr_range(cell).len()
    }

    pub fn neighbours(&self, cell: CellId) -> &[CellId] {
        &self.neighbors[self.csr_range(cell)]
    }

    pub fn edges_of(&self, cell: CellId) -> &[EdgeId] {
        &self.cell_edges[self.csr_range(cell)]
    }

    pub fn corners_of(&self, cell: CellId) -> &[CornerId] {
        &self.cell_corners[self.csr_range(cell)]
    }

    pub fn edge_between(&self, a: CellId, b: CellId) -> Option<EdgeId> {
        let slot = self.neighbours(a).iter().position(|&n| n == b)?;
        Some(self.edges_of(a)[slot])
    }

    pub fn cells(&self) -> impl Iterator<Item = CellId> + use<> {
        (0..self.cell_count).map(CellId)
    }

    pub fn edge_count(&self) -> u32 {
        self.edge_cells.len() as u32
    }

    pub fn corner_count(&self) -> u32 {
        self.corners.len() as u32
    }
}
