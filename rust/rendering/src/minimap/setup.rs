//! Spawns the minimap scene (flat-color map quad, river lines) and draws the
//! main camera's viewport rectangle, all on [`MINIMAP_LAYER`].

use bevy::camera::visibility::RenderLayers;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::sprite_render::MeshMaterial2d;

use crate::borders::{MAX_PLAYERS, OwnerTileData};
use crate::camera::MainCamera;
use crate::colors::player_color;
use crate::layout::{HEX_SIZE, corner_position, map_bounds};
use crate::minimap::{
    MINIMAP_LAYER, MinimapMaterial, MinimapParams, MinimapRiverMaterial, MinimapRiverParams,
    PALETTE_LEN,
};
use crate::terrain::TerrainTileData;
use crate::{MapScoped, SimState, WorldMap};

const MAP_Z: f32 = 0.0;
const RIVER_Z: f32 = 1.0;

/// Flat tile colors, ported from the TS minimap (`src/renderer/minimap.ts`),
/// indexed by terrain id: deep, shallow, then land climates; mountains last.
const PALETTE: [Color; PALETTE_LEN] = [
    Color::srgb_u8(0x25, 0x61, 0x9a), // deep sea
    Color::srgb_u8(0x43, 0x83, 0xb5), // shallow sea
    Color::srgb_u8(0x6c, 0x9b, 0x2b), // tropical
    Color::srgb_u8(0xb4, 0xa7, 0x3f), // savanna
    Color::srgb_u8(0xc7, 0xbd, 0x93), // desert
    Color::srgb_u8(0x51, 0x67, 0x33), // temperate
    Color::srgb_u8(0x9c, 0xb3, 0xb6), // tundra
    Color::srgb_u8(0xe5, 0xe5, 0xe5), // arctic
    Color::srgb_u8(0x66, 0x66, 0x66), // mountains
];

/// Rivers stroke in the deep-sea color, like the TS minimap.
const RIVER_COLOR: Color = Color::srgb_u8(0x25, 0x61, 0x9a);

const VIEW_RECT_COLOR: Color = Color::WHITE;
const VIEW_RECT_LINE_WIDTH: f32 = 2.0;

/// Gizmos visible only to the minimap camera (the viewport rectangle).
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct MinimapGizmos;

pub fn configure_gizmos(mut config_store: ResMut<GizmoConfigStore>) {
    let (config, _) = config_store.config_mut::<MinimapGizmos>();
    config.render_layers = RenderLayers::layer(MINIMAP_LAYER);
    config.line.width = VIEW_RECT_LINE_WIDTH;
}

/// Spawns the flat-color map quad.
pub fn setup(
    mut commands: Commands,
    map: Res<WorldMap>,
    sim: Option<Res<SimState>>,
    tile_data: Res<TerrainTileData>,
    owner_data: Res<OwnerTileData>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut minimap_materials: ResMut<Assets<MinimapMaterial>>,
) {
    let bounds = map_bounds(&map.0);
    let mut player_colors = [Vec4::ZERO; MAX_PLAYERS];
    if let Some(sim) = &sim {
        for (i, player) in sim.0.players.iter().take(MAX_PLAYERS).enumerate() {
            player_colors[i] =
                Vec4::from_array(player_color(&player.primary_color).to_linear().to_f32_array());
        }
    }
    let material = minimap_materials.add(MinimapMaterial {
        params: MinimapParams {
            colors: PALETTE.map(|color| color.to_linear().to_vec4()),
            player_colors,
            map_size: Vec2::new(map.0.width as f32, map.0.height as f32),
            hex_size: HEX_SIZE,
        },
        tile_data: tile_data.0.clone(),
        owner_data: owner_data.0.clone(),
    });
    commands.spawn((
        MapScoped,
        Mesh2d(meshes.add(Rectangle::new(bounds.width(), bounds.height()))),
        MeshMaterial2d(material),
        Transform::from_translation(bounds.center().extend(MAP_Z)),
        RenderLayers::layer(MINIMAP_LAYER),
    ));
}

/// Spawns the river polylines.
pub fn spawn_rivers(
    mut commands: Commands,
    map: Res<WorldMap>,
    tile_data: Res<TerrainTileData>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut river_materials: ResMut<Assets<MinimapRiverMaterial>>,
) {
    let Some(mesh) = river_lines_mesh(&map.0) else {
        return;
    };
    commands.spawn((
        MapScoped,
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(river_materials.add(MinimapRiverMaterial {
            params: MinimapRiverParams {
                color: RIVER_COLOR.to_linear().to_vec4(),
                map_size: Vec2::new(map.0.width as f32, map.0.height as f32),
                hex_size: HEX_SIZE,
            },
            tile_data: tile_data.0.clone(),
        })),
        Transform::from_xyz(0.0, 0.0, RIVER_Z),
        RenderLayers::layer(MINIMAP_LAYER),
    ));
}

/// One line segment per river path edge. Rivers are generator-only, so the
/// mesh is built once.
fn river_lines_mesh(map: &data::MapData) -> Option<Mesh> {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    for river in &map.rivers.rivers {
        for pair in river.path.windows(2) {
            positions.push(corner_position(pair[0]).extend(0.0).to_array());
            positions.push(corner_position(pair[1]).extend(0.0).to_array());
        }
    }
    if positions.is_empty() {
        return None;
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::LineList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    Some(mesh)
}

/// Draws the main camera's world-space viewport as a rectangle outline the
/// minimap camera renders.
pub fn draw_view_rect(
    mut gizmos: Gizmos<MinimapGizmos>,
    camera: Single<(&Transform, &Projection), With<MainCamera>>,
) {
    let (transform, projection) = *camera;
    let Projection::Orthographic(orthographic) = projection else {
        return;
    };
    let center = transform.translation.truncate() + orthographic.area.center();
    gizmos.rect_2d(
        Isometry2d::from_translation(center),
        orthographic.area.size(),
        VIEW_RECT_COLOR,
    );
}
