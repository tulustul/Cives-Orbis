//! Terrain chunk meshes: the spherical Delaunay triangulation of cell
//! centers (each triangle = one grid corner, spanning 3 cells), subdivided
//! and re-projected onto the sphere so the flatten transition and the
//! horizon stay smooth. Every vertex carries the 3 cell ids and the 3 cell
//! center positions of its source triangle: the fragment shader blends the
//! cells by exact distance, the direct generalization of the old 3-nearest-
//! hex-centers blend.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh, MeshVertexAttribute, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::VertexFormat;
use data::SphereGrid;

use super::ChunkGrid;

pub const ATTRIBUTE_CELL_IDS: MeshVertexAttribute =
    MeshVertexAttribute::new("CellIds", 988541001, VertexFormat::Uint32x3);
pub const ATTRIBUTE_CELL_CENTER_A: MeshVertexAttribute =
    MeshVertexAttribute::new("CellCenterA", 988541002, VertexFormat::Float32x3);
pub const ATTRIBUTE_CELL_CENTER_B: MeshVertexAttribute =
    MeshVertexAttribute::new("CellCenterB", 988541003, VertexFormat::Float32x3);
pub const ATTRIBUTE_CELL_CENTER_C: MeshVertexAttribute =
    MeshVertexAttribute::new("CellCenterC", 988541004, VertexFormat::Float32x3);

/// Post-subdivision edges subtend at most roughly this arc.
const TARGET_EDGE_ARC: f32 = 0.026;
const MAX_SUBDIVISIONS: u32 = 8;

/// One mesh per non-empty chunk, keyed by chunk id.
pub fn build_terrain_chunks(grid: &SphereGrid, radius: f32) -> Vec<(u32, Mesh)> {
    let chunks = ChunkGrid::for_grid(grid);
    let mean_edge_arc = (4.0 * std::f32::consts::PI / grid.cell_count as f32).sqrt();
    let subdivisions = ((mean_edge_arc / TARGET_EDGE_ARC).ceil() as u32).clamp(1, MAX_SUBDIVISIONS);

    let mut builders: Vec<ChunkBuilder> = (0..chunks.chunk_count())
        .map(|_| ChunkBuilder::default())
        .collect();

    for corner in 0..grid.corner_count() {
        let cells = grid.corner_cells[corner as usize];
        let mut ids = [cells[0].0, cells[1].0, cells[2].0];
        let mut points = ids.map(|id| Vec3::from(grid.centers[id as usize]));
        // corner_cells is sorted by id; orient CCW viewed from outside.
        if (points[1] - points[0])
            .cross(points[2] - points[0])
            .dot(points[0] + points[1] + points[2])
            < 0.0
        {
            ids.swap(1, 2);
            points.swap(1, 2);
        }
        let centroid = (points[0] + points[1] + points[2]).normalize();
        let chunk = chunks.chunk_of(centroid);
        builders[chunk as usize].add_triangle(ids, points, subdivisions, radius);
    }

    builders
        .into_iter()
        .enumerate()
        .filter(|(_, builder)| !builder.indices.is_empty())
        .map(|(chunk, builder)| (chunk as u32, builder.into_mesh()))
        .collect()
}

#[derive(Default)]
struct ChunkBuilder {
    positions: Vec<[f32; 3]>,
    cell_ids: Vec<[u32; 3]>,
    center_a: Vec<[f32; 3]>,
    center_b: Vec<[f32; 3]>,
    center_c: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl ChunkBuilder {
    /// k-fold triangular subdivision, every new vertex re-projected onto the
    /// sphere. Vertices are shared within a source triangle but not across
    /// triangles (their cell attributes differ).
    fn add_triangle(&mut self, ids: [u32; 3], points: [Vec3; 3], k: u32, radius: f32) {
        let base = self.positions.len() as u32;
        let centers = points.map(|p| (p * radius).to_array());
        // Rows i = 0..=k, row i has i + 1 vertices.
        for i in 0..=k {
            for j in 0..=i {
                let w1 = i as f32 / k as f32 - j as f32 / k as f32;
                let w2 = j as f32 / k as f32;
                let w0 = 1.0 - w1 - w2;
                let position =
                    (points[0] * w0 + points[1] * w1 + points[2] * w2).normalize() * radius;
                self.positions.push(position.to_array());
                self.cell_ids.push(ids);
                self.center_a.push(centers[0]);
                self.center_b.push(centers[1]);
                self.center_c.push(centers[2]);
            }
        }
        let row_start = |i: u32| base + i * (i + 1) / 2;
        for i in 0..k {
            for j in 0..=i {
                let top = row_start(i) + j;
                let below_left = row_start(i + 1) + j;
                self.indices
                    .extend_from_slice(&[top, below_left, below_left + 1]);
                if j < i {
                    self.indices
                        .extend_from_slice(&[top, below_left + 1, top + 1]);
                }
            }
        }
    }

    fn into_mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(ATTRIBUTE_CELL_IDS, self.cell_ids)
        .with_inserted_attribute(ATTRIBUTE_CELL_CENTER_A, self.center_a)
        .with_inserted_attribute(ATTRIBUTE_CELL_CENTER_B, self.center_b)
        .with_inserted_attribute(ATTRIBUTE_CELL_CENTER_C, self.center_c)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn positions(mesh: &Mesh) -> &Vec<[f32; 3]> {
        match mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
            VertexAttributeValues::Float32x3(values) => values,
            _ => panic!("unexpected position format"),
        }
    }

    #[test]
    fn vertices_lie_on_the_sphere_and_triangles_cover_all_corners() {
        let grid = SphereGrid::build(500, 42);
        let radius = 1000.0;
        let chunks = build_terrain_chunks(&grid, radius);
        assert!(!chunks.is_empty());

        let mut total_triangles = 0;
        for (_, mesh) in &chunks {
            for position in positions(mesh) {
                let length = Vec3::from(*position).length();
                assert!(
                    (length - radius).abs() < radius * 1e-4,
                    "vertex off the sphere: {length}"
                );
            }
            total_triangles += mesh.indices().unwrap().len() / 3;
        }
        // k-fold subdivision turns each source triangle into k².
        let mean_edge_arc = (4.0 * std::f32::consts::PI / 500.0f32).sqrt();
        let k = ((mean_edge_arc / TARGET_EDGE_ARC).ceil() as usize).clamp(1, 8);
        assert_eq!(
            total_triangles,
            grid.corner_count() as usize * k * k,
            "subdivided triangle count"
        );
    }

    #[test]
    fn cell_ids_match_corner_cells() {
        let grid = SphereGrid::build(500, 42);
        let chunks = build_terrain_chunks(&grid, 1000.0);
        let mut seen: std::collections::HashSet<[u32; 3]> = Default::default();
        for (_, mesh) in &chunks {
            let VertexAttributeValues::Uint32x3(ids) =
                mesh.attribute(ATTRIBUTE_CELL_IDS).unwrap()
            else {
                panic!("unexpected cell id format");
            };
            for triple in ids {
                let mut sorted = *triple;
                sorted.sort();
                seen.insert(sorted);
            }
        }
        let expected: std::collections::HashSet<[u32; 3]> = grid
            .corner_cells
            .iter()
            .map(|cells| [cells[0].0, cells[1].0, cells[2].0])
            .collect();
        assert_eq!(seen, expected);
    }

    #[test]
    fn build_is_deterministic() {
        let grid = SphereGrid::build(500, 7);
        let a = build_terrain_chunks(&grid, 1000.0);
        let b = build_terrain_chunks(&grid, 1000.0);
        assert_eq!(a.len(), b.len());
        for ((chunk_a, mesh_a), (chunk_b, mesh_b)) in a.iter().zip(&b) {
            assert_eq!(chunk_a, chunk_b);
            assert_eq!(positions(mesh_a), positions(mesh_b));
        }
    }
}
