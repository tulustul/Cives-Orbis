//! Rebakes dirty QuadStore chunks into per-chunk mesh entities. Vertices
//! carry the sphere anchor plus a billboard offset; depth testing with alpha
//! masking replaces the old 2D y-sort, so bakes need no paint ordering.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::MapScoped;
use crate::globe::ATTRIBUTE_ANCHOR_CELL;
use crate::quads::material::{ATTRIBUTE_QUAD_OFFSET, QuadsMaterial};
use crate::quads::store::{QuadId, QuadStore, StaticQuad};

/// Marks a chunk's mesh entity.
#[derive(Component)]
pub struct QuadChunk;

/// Render-side state of the chunk grid: the shared material and the lazily
/// created mesh entity per non-empty chunk.
#[derive(Resource)]
pub struct QuadChunkRenderState {
    material: Handle<QuadsMaterial>,
    entities: Vec<Option<(Entity, Handle<Mesh>)>>,
}

impl QuadChunkRenderState {
    pub fn new(chunk_count: usize, material: Handle<QuadsMaterial>) -> Self {
        Self {
            material,
            entities: (0..chunk_count).map(|_| None).collect(),
        }
    }
}

/// Quads of a chunk in stable id order, so bakes are deterministic.
fn sorted_quads(quads: &[(QuadId, StaticQuad)]) -> Vec<StaticQuad> {
    let mut quads = quads.to_vec();
    quads.sort_unstable_by_key(|&(id, _)| id);
    quads.into_iter().map(|(_, quad)| quad).collect()
}

/// Bakes a chunk's quads into one mesh of billboard rectangles.
fn build_chunk_mesh(quads: &[StaticQuad]) -> Mesh {
    let mut positions = Vec::with_capacity(quads.len() * 4);
    let mut offsets = Vec::with_capacity(quads.len() * 4);
    let mut uvs = Vec::with_capacity(quads.len() * 4);
    let mut colors = Vec::with_capacity(quads.len() * 4);
    let mut cells = Vec::with_capacity(quads.len() * 4);
    let mut indices = Vec::with_capacity(quads.len() * 6);

    for quad in quads {
        let base_index = positions.len() as u32;
        let half = quad.size.x / 2.0;
        positions.extend([quad.base.to_array(); 4]);
        offsets.extend([
            [-half, 0.0],
            [half, 0.0],
            [half, quad.size.y],
            [-half, quad.size.y],
        ]);
        let (u0, u1) = if quad.flip_x { (1.0, 0.0) } else { (0.0, 1.0) };
        uvs.extend([[u0, 1.0], [u1, 1.0], [u1, 0.0], [u0, 0.0]]);
        let color = [quad.tint.x, quad.tint.y, quad.tint.z, quad.layer as f32];
        colors.extend([color; 4]);
        cells.extend([quad.cell.0; 4]);
        indices.extend([0, 1, 2, 0, 2, 3].map(|corner| base_index + corner));
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(ATTRIBUTE_QUAD_OFFSET, offsets)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(ATTRIBUTE_ANCHOR_CELL, cells)
    .with_inserted_indices(Indices::U32(indices))
}

/// Rebuilds the mesh of every chunk whose quads changed this frame. Runs after
/// [`crate::QuadProducersSet`] so producer writes land the same frame.
pub fn rebake_dirty_chunks(
    mut commands: Commands,
    mut store: ResMut<QuadStore>,
    mut state: ResMut<QuadChunkRenderState>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let state = &mut *state;
    for chunk in store.drain_dirty() {
        let quads = store.chunk_quads(chunk);
        let slot = &mut state.entities[chunk as usize];
        if quads.is_empty() {
            // Dropping the strong mesh handle frees the asset.
            if let Some((entity, _)) = slot.take() {
                commands.entity(entity).despawn();
            }
            continue;
        }
        let mesh = build_chunk_mesh(&sorted_quads(quads));
        match slot {
            Some((_, handle)) => {
                let _ = meshes.insert(handle.id(), mesh);
            }
            None => {
                let handle = meshes.add(mesh);
                let entity = commands
                    .spawn((
                        QuadChunk,
                        MapScoped,
                        Mesh3d(handle.clone()),
                        MeshMaterial3d(state.material.clone()),
                        // The flatten transform moves vertices arbitrarily
                        // far from their baked positions.
                        NoFrustumCulling,
                    ))
                    .id();
                *slot = Some((entity, handle));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    use data::CellId;

    fn quad(base: Vec3, layer: u16, flip_x: bool) -> StaticQuad {
        StaticQuad {
            base,
            size: Vec2::new(40.0, 60.0),
            layer,
            flip_x,
            tint: Vec3::ONE,
            cell: CellId(7),
        }
    }

    fn positions(mesh: &Mesh) -> &Vec<[f32; 3]> {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        positions
    }

    #[test]
    fn build_chunk_mesh_emits_expected_layout() {
        let base = Vec3::new(1000.0, 50.0, -20.0);
        let mesh = build_chunk_mesh(&[quad(base, 2, false), quad(base, 1, true)]);

        assert_eq!(positions(&mesh).len(), 8);
        assert_eq!(positions(&mesh)[0], base.to_array());

        let Some(VertexAttributeValues::Float32x2(offsets)) =
            mesh.attribute(ATTRIBUTE_QUAD_OFFSET)
        else {
            panic!("missing offsets");
        };
        assert_eq!(offsets[0], [-20.0, 0.0]);
        assert_eq!(offsets[2], [20.0, 60.0]);

        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("missing uvs");
        };
        // v = 1 at the bottom, 0 at the top; the second quad is flipped.
        assert_eq!(uvs[0], [0.0, 1.0]);
        assert_eq!(uvs[4], [1.0, 1.0]);

        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing colors");
        };
        assert_eq!(colors[0][3], 2.0);
        assert_eq!(colors[4][3], 1.0);

        let Some(VertexAttributeValues::Uint32(cells)) = mesh.attribute(ATTRIBUTE_ANCHOR_CELL)
        else {
            panic!("missing cells");
        };
        assert!(cells.iter().all(|&cell| cell == 7));
    }

    #[test]
    fn bake_is_deterministic() {
        let base = Vec3::new(1000.0, 50.0, -20.0);
        let quads = [quad(base, 0, false), quad(base + Vec3::Y * 30.0, 1, true)];
        let a = build_chunk_mesh(&quads);
        let b = build_chunk_mesh(&quads);
        assert_eq!(positions(&a), positions(&b));
    }
}
