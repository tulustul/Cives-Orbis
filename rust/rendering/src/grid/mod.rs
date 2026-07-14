//! Cell-grid overlay: one baked static mesh drawing every cell boundary as a
//! thin, white, blurred, semitransparent line. Built once per map from the
//! grid's edges (each edge is a ribbon quad along its two Voronoi corners) and
//! lifted just above the terrain. Visibility is switched by the
//! [`crate::GridVisible`] toggle.

mod material;

pub use material::GridMaterial;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use data::{EdgeId, MapData};

use crate::globe::{GlobeShaderParams, globe_radius};
use crate::{GridVisible, MapScoped, WorldMap};

/// Grid lines float this far above the terrain (above borders at 2, below
/// rivers at 3), so they read on top of the surface without z-fighting.
const GRID_LIFT: f32 = 2.5;
/// Line ribbon width in world units (`CELL_SPACING` is 256, so this is thin).
const LINE_WIDTH: f32 = 8.0;

/// Marks the single grid overlay entity so [`sync_grid_visibility`] can find it.
#[derive(Component)]
pub struct GridOverlay;

/// Builds the grid mesh once when a map is created.
pub fn spawn_grid(
    mut commands: Commands,
    map: Res<WorldMap>,
    visible: Res<GridVisible>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GridMaterial>>,
) {
    let radius = globe_radius(map.0.grid.cell_count);
    commands.spawn((
        MapScoped,
        GridOverlay,
        Mesh3d(meshes.add(build_grid_mesh(&map.0))),
        MeshMaterial3d(materials.add(GridMaterial {
            globe: GlobeShaderParams::identity(radius),
        })),
        NoFrustumCulling,
        visibility(visible.0),
    ));
}

/// Reflects the [`GridVisible`] toggle onto the overlay entity.
pub fn sync_grid_visibility(
    visible: Res<GridVisible>,
    mut overlay: Query<&mut Visibility, With<GridOverlay>>,
) {
    for mut vis in &mut overlay {
        *vis = visibility(visible.0);
    }
}

fn visibility(visible: bool) -> Visibility {
    if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

fn build_grid_mesh(map: &MapData) -> Mesh {
    let radius = globe_radius(map.grid.cell_count) + GRID_LIFT;
    let half = LINE_WIDTH * 0.5;

    let edge_count = map.grid.edge_count() as usize;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(edge_count * 4);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(edge_count * 4);
    let mut indices: Vec<u32> = Vec::with_capacity(edge_count * 6);

    for edge in (0..map.grid.edge_count()).map(EdgeId) {
        let [c0, c1] = map.grid.edge_corners[edge.0 as usize];
        let a = Vec3::from(map.grid.corners[c0.0 as usize]) * radius;
        let b = Vec3::from(map.grid.corners[c1.0 as usize]) * radius;
        let dir = (b - a).normalize_or_zero();
        // Ribbon normal at each end: perpendicular to the edge, in the local
        // tangent plane (so the quad hugs the sphere).
        let na = a.normalize().cross(dir).normalize_or_zero() * half;
        let nb = b.normalize().cross(dir).normalize_or_zero() * half;

        let base = positions.len() as u32;
        positions.extend([
            (a - na).to_array(),
            (a + na).to_array(),
            (b + nb).to_array(),
            (b - nb).to_array(),
        ]);
        // V spans the ribbon width for the fragment feather; U is unused.
        uvs.extend([[0.0, 0.0], [0.0, 1.0], [0.0, 1.0], [0.0, 0.0]]);
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    use data::SphereGrid;

    #[test]
    fn one_ribbon_quad_per_edge() {
        let map = MapData::new(SphereGrid::build(500, 1));
        let mesh = build_grid_mesh(&map);
        let edges = map.grid.edge_count() as usize;

        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        assert_eq!(positions.len(), edges * 4);

        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("missing indices");
        };
        assert_eq!(indices.len(), edges * 6);
    }
}
