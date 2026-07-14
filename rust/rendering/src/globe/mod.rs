//! Globe geometry shared by all drawers: world scale, cube-face chunking of
//! the Delaunay triangulation, and the chunked terrain mesh builder.

mod mesh;
mod transform;

pub use mesh::{ATTRIBUTE_CELL_CENTER_A, ATTRIBUTE_CELL_CENTER_B, ATTRIBUTE_CELL_CENTER_C,
    ATTRIBUTE_CELL_IDS, build_terrain_chunks};
pub use transform::{GlobeShaderParams, GlobeTransform};

use bevy::mesh::MeshVertexAttribute;
use bevy::prelude::*;
use bevy::render::render_resource::VertexFormat;
use data::SphereGrid;

/// The cell a mesh vertex is anchored to for fog lookups (decor quads,
/// river samples).
pub const ATTRIBUTE_ANCHOR_CELL: MeshVertexAttribute =
    MeshVertexAttribute::new("AnchorCell", 988541011, VertexFormat::Uint32);

/// Mean world-space distance between neighbouring cell centers — ≈ the old
/// hex width, so texture scales, decor sizes and river widths keep their
/// tuned numbers.
pub const CELL_SPACING: f32 = 256.0;

/// Sphere radius for a given cell count: mean cell spacing stays constant,
/// the world grows with cell count.
pub fn globe_radius(cell_count: u32) -> f32 {
    CELL_SPACING * (cell_count as f32 / (4.0 * std::f32::consts::PI)).sqrt()
}

/// Cube-face chunk grid: triangles bucket by the cube face their centroid
/// hits and an m×m grid on that face (gnomonic square coords). Chunks give
/// frustum-cullable meshes and double as the decor/quad chunk key.
#[derive(Clone, Copy, Debug)]
pub struct ChunkGrid {
    /// Cells per face edge; chunk count = 6 m².
    pub m: u32,
}

impl ChunkGrid {
    /// Sized so a chunk holds roughly 300–500 cells.
    pub fn for_grid(grid: &SphereGrid) -> Self {
        let m = ((grid.cell_count as f32 / (6.0 * 400.0)).sqrt().ceil() as u32).max(1);
        Self { m }
    }

    pub fn chunk_count(&self) -> u32 {
        6 * self.m * self.m
    }

    /// Chunk of a unit direction: dominant axis picks the cube face, the
    /// gnomonic (u, v) on that face pick the grid cell.
    pub fn chunk_of(&self, direction: Vec3) -> u32 {
        let abs = direction.abs();
        let (face, u, v) = if abs.x >= abs.y && abs.x >= abs.z {
            let inverse = 1.0 / abs.x;
            if direction.x > 0.0 {
                (0, -direction.z * inverse, direction.y * inverse)
            } else {
                (1, direction.z * inverse, direction.y * inverse)
            }
        } else if abs.y >= abs.z {
            let inverse = 1.0 / abs.y;
            if direction.y > 0.0 {
                (2, direction.x * inverse, -direction.z * inverse)
            } else {
                (3, direction.x * inverse, direction.z * inverse)
            }
        } else {
            let inverse = 1.0 / abs.z;
            if direction.z > 0.0 {
                (4, direction.x * inverse, direction.y * inverse)
            } else {
                (5, -direction.x * inverse, direction.y * inverse)
            }
        };
        let m = self.m as f32;
        let col = (((u + 1.0) * 0.5 * m) as u32).min(self.m - 1);
        let row = (((v + 1.0) * 0.5 * m) as u32).min(self.m - 1);
        face * self.m * self.m + row * self.m + col
    }
}
