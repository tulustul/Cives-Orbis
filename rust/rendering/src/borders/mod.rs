//! Territory borders: one baked overlay mesh over all owned cells — a
//! translucent fill fan per cell plus opaque two-tone bands along edges
//! facing a different owner (or unowned land). Rebuilt whenever the sim
//! changes; ownership painting writes `SimState`, so change detection is the
//! refresh signal.

mod material;

pub use material::BordersMaterial;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::colors::player_color;
use crate::globe::{GlobeShaderParams, globe_radius};
use crate::{MapScoped, SimState, WorldMap};

/// Borders float this far above the terrain (under rivers at 3).
const SURFACE_LIFT: f32 = 2.0;
/// Primary border band, world units inward from the cell boundary.
const BORDER_WIDTH: f32 = 20.0;
/// Secondary accent band inside the primary one.
const ACCENT_WIDTH: f32 = 10.0;
const FILL_ALPHA: f32 = 0.10;

/// The borders overlay entity and its mesh, rebuilt in place.
#[derive(Resource, Default)]
pub struct BordersLayer {
    entity: Option<(Entity, Handle<Mesh>)>,
}

pub fn refresh_borders(
    mut commands: Commands,
    map: Res<WorldMap>,
    sim: Res<SimState>,
    mut layer: ResMut<BordersLayer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BordersMaterial>>,
) {
    let mesh = build_borders_mesh(&map.0, &sim.0);
    match &layer.entity {
        Some((_, handle)) => {
            let _ = meshes.insert(handle.id(), mesh);
        }
        None => {
            let handle = meshes.add(mesh);
            let radius = globe_radius(map.0.grid.cell_count);
            let entity = commands
                .spawn((
                    MapScoped,
                    Mesh3d(handle.clone()),
                    MeshMaterial3d(materials.add(BordersMaterial {
                        globe: GlobeShaderParams::identity(radius),
                    })),
                    NoFrustumCulling,
                ))
                .id();
            layer.entity = Some((entity, handle));
        }
    }
}

struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn triangle(&mut self, points: [Vec3; 3], color: [f32; 4]) {
        let base = self.positions.len() as u32;
        self.positions.extend(points.map(|p| p.to_array()));
        self.colors.extend([color; 3]);
        self.indices.extend([base, base + 1, base + 2]);
    }

    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: [f32; 4]) {
        self.triangle([a, b, c], color);
        self.triangle([a, c, d], color);
    }
}

fn build_borders_mesh(map: &data::MapData, sim: &sim::GameState) -> Mesh {
    let radius = globe_radius(map.grid.cell_count) + SURFACE_LIFT;
    let mut builder = MeshBuilder {
        positions: Vec::new(),
        colors: Vec::new(),
        indices: Vec::new(),
    };

    for cell in map.grid.cells() {
        let Some(owner) = sim.cell_owner(cell) else {
            continue;
        };
        let player = sim.player(owner);
        let primary = player_color(&player.primary_color).to_linear();
        let secondary = player_color(&player.secondary_color).to_linear();
        let fill = [primary.red, primary.green, primary.blue, FILL_ALPHA];
        let line = [primary.red, primary.green, primary.blue, 1.0];
        let accent = [secondary.red, secondary.green, secondary.blue, 1.0];

        let center = Vec3::from(map.grid.centers[cell.0 as usize]) * radius;
        let corners: Vec<Vec3> = map
            .grid
            .corners_of(cell)
            .iter()
            .map(|&corner| Vec3::from(map.grid.corners[corner.0 as usize]) * radius)
            .collect();
        let degree = corners.len();
        // Vertices pulled toward the center by a world-unit inset.
        let inset = |corner: Vec3, width: f32| -> Vec3 {
            let distance = corner.distance(center);
            corner.lerp(center, (width / distance).min(1.0))
        };

        let neighbours = map.grid.neighbours(cell);
        for i in 0..degree {
            let a = corners[i];
            let b = corners[(i + 1) % degree];
            builder.triangle([center, a, b], fill);

            if sim.cell_owner(neighbours[i]) == Some(owner) {
                continue;
            }
            let a1 = inset(a, BORDER_WIDTH);
            let b1 = inset(b, BORDER_WIDTH);
            builder.quad(a, b, b1, a1, line);
            let a2 = inset(a, BORDER_WIDTH + ACCENT_WIDTH);
            let b2 = inset(b, BORDER_WIDTH + ACCENT_WIDTH);
            builder.quad(a1, b1, b2, a2, accent);
        }
    }

    // A valid (if empty) mesh even with no territory painted.
    if builder.positions.is_empty() {
        builder.triangle([Vec3::ZERO; 3], [0.0; 4]);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, builder.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, builder.colors)
    .with_inserted_indices(Indices::U32(builder.indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    use data::{CellId, SphereGrid};

    #[test]
    fn bands_appear_exactly_on_owner_boundaries() {
        let map = data::MapData::new(SphereGrid::build(500, 1));
        let mut sim = sim::GameState::new_game(1, &map, &[CellId(10), CellId(300)]);
        // Player 0 owns cell 10 and one neighbour; player 1 owns cell 300.
        let neighbour = map.grid.neighbours(CellId(10))[0];
        sim.set_cell_owner(CellId(10), Some(sim::PlayerId(0)));
        sim.set_cell_owner(neighbour, Some(sim::PlayerId(0)));
        sim.set_cell_owner(CellId(300), Some(sim::PlayerId(1)));

        let mesh = build_borders_mesh(&map, &sim);
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        // Fills: one fan triangle per boundary slot of 3 owned cells. Bands:
        // two quads (4 triangles) per non-friendly edge; the shared edge of
        // the two player-0 cells contributes none.
        let degree_sum: usize = [CellId(10), neighbour, CellId(300)]
            .iter()
            .map(|&cell| map.grid.degree(cell))
            .sum();
        let fill_triangles = degree_sum;
        let band_edges = degree_sum - 2;
        assert_eq!(
            positions.len(),
            fill_triangles * 3 + band_edges * 4 * 3,
            "unexpected geometry for {degree_sum} slots"
        );
    }
}
