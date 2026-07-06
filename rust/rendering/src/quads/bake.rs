//! Rebakes dirty QuadStore chunks into per-chunk Mesh2d entities.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::sprite_render::MeshMaterial2d;

use crate::MapScoped;
use crate::quads::material::QuadsMaterial;
use crate::quads::store::{QuadId, QuadStore, StaticQuad};

const QUADS_Z_BASE: f32 = 10.0;
const Y_SORT_FACTOR: f32 = 1e-4;
/// Deterministic z tiebreak between same-row chunks so Transparent2d ordering
/// is stable frame to frame. One f32 ULP at the maximum chunk z (~12.7) is
/// ~1e-6, and the accumulated column term stays far below one chunk-row z
/// step (~0.18).
const COLUMN_Z_EPSILON: f32 = 1e-5;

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

/// Quads of a chunk in paint order: back (high y) to front (low y), with the
/// stable id as tiebreak so bakes are deterministic.
fn sorted_quads(quads: &[(QuadId, StaticQuad)]) -> Vec<StaticQuad> {
    let mut quads = quads.to_vec();
    quads.sort_unstable_by(|(a_id, a), (b_id, b)| {
        b.base.y.total_cmp(&a.base.y).then(a_id.cmp(b_id))
    });
    quads.into_iter().map(|(_, quad)| quad).collect()
}

/// Bakes a chunk's quads (already in paint order) into a mesh of textured
/// rectangles plus its bounding box. Vertices are world-space; the chunk
/// entity's transform only carries z.
fn build_chunk_mesh(quads: &[StaticQuad]) -> (Mesh, Aabb) {
    let mut positions = Vec::with_capacity(quads.len() * 4);
    let mut uvs = Vec::with_capacity(quads.len() * 4);
    let mut colors = Vec::with_capacity(quads.len() * 4);
    let mut indices = Vec::with_capacity(quads.len() * 6);
    let mut min = Vec2::MAX;
    let mut max = Vec2::MIN;

    for quad in quads {
        let left = quad.base.x - quad.size.x / 2.0;
        let right = quad.base.x + quad.size.x / 2.0;
        let bottom = quad.base.y;
        let top = quad.base.y + quad.size.y;
        min = min.min(Vec2::new(left, bottom));
        max = max.max(Vec2::new(right, top));

        let base_index = positions.len() as u32;
        positions.extend([
            [left, bottom, 0.0],
            [right, bottom, 0.0],
            [right, top, 0.0],
            [left, top, 0.0],
        ]);
        let (u0, u1) = if quad.flip_x { (1.0, 0.0) } else { (0.0, 1.0) };
        uvs.extend([[u0, 1.0], [u1, 1.0], [u1, 0.0], [u0, 0.0]]);
        let color = [quad.tint.x, quad.tint.y, quad.tint.z, quad.layer as f32];
        colors.extend([color; 4]);
        indices.extend([0, 1, 2, 0, 2, 3].map(|corner| base_index + corner));
    }

    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices));
    let aabb = Aabb::from_min_max(min.extend(0.0), max.extend(0.0));
    (mesh, aabb)
}

fn chunk_transform(store: &QuadStore, chunk: u32) -> Transform {
    let column = chunk % store.cols();
    Transform::from_xyz(
        0.0,
        0.0,
        QUADS_Z_BASE - store.chunk_bottom_y(chunk) * Y_SORT_FACTOR
            + column as f32 * COLUMN_Z_EPSILON,
    )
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
        let (mesh, aabb) = build_chunk_mesh(&sorted_quads(quads));
        match slot {
            Some((entity, handle)) => {
                let _ = meshes.insert(handle.id(), mesh);
                // Bevy never refreshes an existing Aabb for a replaced mesh
                // asset; keep bounds in sync ourselves.
                commands.entity(*entity).insert(aabb);
            }
            None => {
                let handle = meshes.add(mesh);
                let entity = commands
                    .spawn((
                        QuadChunk,
                        MapScoped,
                        Mesh2d(handle.clone()),
                        MeshMaterial2d(state.material.clone()),
                        chunk_transform(&store, chunk),
                        aabb,
                        NoAutoAabb,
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

    fn quad(base: Vec2, layer: u16, flip_x: bool) -> StaticQuad {
        StaticQuad {
            base,
            size: Vec2::new(40.0, 60.0),
            layer,
            flip_x,
            tint: Vec3::ONE,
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
    fn sorted_quads_orders_back_to_front_with_id_tiebreak() {
        let store_entries = vec![
            (QuadId(1), quad(Vec2::new(0.0, -100.0), 0, false)),
            (QuadId(0), quad(Vec2::new(0.0, -100.0), 1, false)),
            (QuadId(2), quad(Vec2::new(0.0, 50.0), 2, false)),
        ];
        let sorted = sorted_quads(&store_entries);
        // Highest y first; equal y falls back to id order.
        assert_eq!(sorted[0].layer, 2);
        assert_eq!(sorted[1].layer, 1);
        assert_eq!(sorted[2].layer, 0);
    }

    #[test]
    fn build_chunk_mesh_emits_expected_layout() {
        let quads = [
            quad(Vec2::new(0.0, 0.0), 2, false),
            quad(Vec2::new(100.0, -50.0), 1, true),
        ];
        let (mesh, _) = build_chunk_mesh(&quads);

        let positions = positions(&mesh);
        assert_eq!(positions.len(), 8);
        assert_eq!(positions[0], [-20.0, 0.0, 0.0]);
        assert_eq!(positions[2], [20.0, 60.0, 0.0]);

        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("missing uvs");
        };
        // v = 1 at the bottom, 0 at the top; the second quad is flipped.
        assert_eq!(uvs[0], [0.0, 1.0]);
        assert_eq!(uvs[2], [1.0, 0.0]);
        assert_eq!(uvs[4], [1.0, 1.0]);
        assert_eq!(uvs[6], [0.0, 0.0]);

        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing colors");
        };
        assert_eq!(colors[0][3], 2.0);
        assert_eq!(colors[4][3], 1.0);

        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("missing indices");
        };
        assert_eq!(indices.len(), 12);
        assert_eq!(&indices[6..], &[4, 5, 6, 4, 6, 7]);
    }

    #[test]
    fn bake_is_deterministic() {
        let quads = [
            quad(Vec2::new(0.0, 0.0), 0, false),
            quad(Vec2::new(30.0, -20.0), 1, true),
        ];
        let (a, _) = build_chunk_mesh(&quads);
        let (b, _) = build_chunk_mesh(&quads);
        assert_eq!(positions(&a), positions(&b));
    }

    #[test]
    fn aabb_covers_quad_corners() {
        let (_, aabb) = build_chunk_mesh(&[quad(Vec2::new(10.0, -30.0), 0, false)]);
        assert_eq!(Vec3::from(aabb.min()), Vec3::new(-10.0, -30.0, 0.0));
        assert_eq!(Vec3::from(aabb.max()), Vec3::new(30.0, 30.0, 0.0));
    }
}
