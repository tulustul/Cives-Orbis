//! Reusable per-tile hex overlay layer — the Bevy port of the TS `HexDrawer`
//! (`src/renderer/hexDrawer.ts`). A layer owns one hex-bounds quad mesh shared
//! by all of its tiles; each tile is one entity carrying a [`MeshTag`] as the
//! per-instance data (Bevy batches same-mesh + same-material entities into
//! instanced draws). Concrete drawers (player borders today; unit/city ranges
//! later) bring their own `Material2d` and tag encoding, and their shaders
//! share `shaders/hex_drawer.wgsl` for the per-edge distance field.

use std::collections::HashMap;

use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::sprite_render::{Material2d, MeshMaterial2d};

use crate::layout::{HEX_SIZE, SQRT3, tile_center};
use crate::MapScoped;

/// The quad covers the full pointy-top hex bounds. Its UVs hold the TS
/// `point` coordinate — the offset from the hex center scaled so an edge
/// center lies at distance 0.5 (matching the unit normals in
/// `hex_drawer.wgsl`) — so the vertex shader just forwards them.
const HALF_WIDTH: f32 = SQRT3 * HEX_SIZE / 2.0;
const POINT_Y_EXTENT: f32 = 1.0 / SQRT3;

/// A set of per-tile hex overlay entities sharing one mesh and material.
pub struct HexLayer {
    mesh: Handle<Mesh>,
    entities: HashMap<(u32, u32), (Entity, u32)>,
}

impl HexLayer {
    pub fn new(meshes: &mut Assets<Mesh>) -> Self {
        Self {
            mesh: meshes.add(build_hex_quad()),
            entities: HashMap::new(),
        }
    }

    /// Diffs the layer to exactly `desired` (tile -> tag): spawns missing
    /// tiles, despawns dropped ones, rewrites changed tags. The entities are
    /// [`MapScoped`], so map teardown despawns them without the layer's help —
    /// reset the owning resource alongside.
    pub fn sync<M: Material2d>(
        &mut self,
        commands: &mut Commands,
        desired: &HashMap<(u32, u32), u32>,
        material: &Handle<M>,
        z: f32,
    ) {
        self.entities.retain(|tile, (entity, _)| {
            let keep = desired.contains_key(tile);
            if !keep {
                commands.entity(*entity).despawn();
            }
            keep
        });
        for (&(x, y), &tag) in desired {
            match self.entities.get_mut(&(x, y)) {
                Some((_, current)) if *current == tag => {}
                Some((entity, current)) => {
                    *current = tag;
                    commands.entity(*entity).insert(MeshTag(tag));
                }
                None => {
                    let entity = commands
                        .spawn((
                            MapScoped,
                            Mesh2d(self.mesh.clone()),
                            MeshMaterial2d(material.clone()),
                            Transform::from_translation(tile_center(x, y).extend(z)),
                            MeshTag(tag),
                        ))
                        .id();
                    self.entities.insert((x, y), (entity, tag));
                }
            }
        }
    }
}

fn build_hex_quad() -> Mesh {
    let mesh = Mesh::from(Rectangle::new(HALF_WIDTH * 2.0, HEX_SIZE * 2.0));
    let uvs: Vec<[f32; 2]> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|positions| positions.as_float3())
        .expect("rectangle mesh has float3 positions")
        .iter()
        .map(|[x, y, _]| {
            [
                x / (HALF_WIDTH * 2.0),
                y / HEX_SIZE * POINT_Y_EXTENT,
            ]
        })
        .collect();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}
