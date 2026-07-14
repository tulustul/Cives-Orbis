//! Globe terrain: chunked Delaunay meshes with a custom material, driven by
//! the per-cell data texture (edits, highlight, fog patch the texture; the
//! meshes never rebake).

mod data_texture;
mod material;

pub use data_texture::{build_cell_data_image, refresh_cells, write_fog, write_highlight};
pub use material::{TerrainMaterial, TerrainParams};

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::prelude::*;

use bevy::camera::visibility::NoFrustumCulling;

use crate::globe::{CELL_SPACING, GlobeShaderParams, build_terrain_chunks, globe_radius};
use crate::{FogOfWarEnabled, HighlightedCells, MapEdited, MapScoped, SimState, WorldMap};

/// Gaussian falloff of a cell's blend weight over distance (in cell
/// spacings); higher = crisper cell boundaries.
const BLEND_SHARPNESS: f32 = 3.0;

/// Array texture with one layer per `terrain_id`; layers past the terrain ids
/// (beach) are paint-only layers used by the shader. Baked with full mip
/// chains by `tools/ktx2.py`, which owns the layer order.
const TERRAIN_ARRAY_TEXTURE: &str = "textures/terrain/array.ktx2";

#[derive(Resource)]
pub struct TerrainAssets {
    texture: Handle<Image>,
    /// Reset by `clear_map_scene` so the next map spawns fresh chunks.
    pub(crate) built: bool,
}

/// Handle to the per-cell data texture, kept so edits can patch it live.
#[derive(Resource)]
pub struct TerrainCellData(pub Handle<Image>);

/// Builds the per-cell data texture when a map is created; shared by the
/// terrain and minimap materials, so both pick up live edits from one image.
pub fn create_cell_data(
    mut commands: Commands,
    map: Res<WorldMap>,
    mut images: ResMut<Assets<Image>>,
) {
    let cell_data = images.add(build_cell_data_image(&map.0));
    commands.insert_resource(TerrainCellData(cell_data));
}

pub fn load_terrain_textures(mut commands: Commands, asset_server: Res<AssetServer>) {
    let texture = asset_server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.asset_usage = RenderAssetUsages::RENDER_WORLD;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                ..default()
            });
        })
        .load(TERRAIN_ARRAY_TEXTURE);
    commands.insert_resource(TerrainAssets {
        texture,
        built: false,
    });
}

/// Waits for the terrain array texture, then spawns the globe's chunk meshes.
pub fn spawn_terrain_when_loaded(
    mut commands: Commands,
    mut assets: ResMut<TerrainAssets>,
    map: Res<WorldMap>,
    cell_data: Res<TerrainCellData>,
    images: Res<Assets<Image>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if assets.built {
        return;
    }
    if !images.contains(&assets.texture) {
        return;
    }

    let radius = globe_radius(map.0.grid.cell_count);
    let material = materials.add(TerrainMaterial {
        params: TerrainParams {
            radius,
            cell_spacing: CELL_SPACING,
            blend_sharpness: BLEND_SHARPNESS,
        },
        cell_data: cell_data.0.clone(),
        terrain_textures: assets.texture.clone(),
        globe: GlobeShaderParams::identity(radius),
    });
    for (_, mesh) in build_terrain_chunks(&map.0.grid, radius) {
        commands.spawn((
            MapScoped,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            // The flatten transform moves vertices far off the sphere-based
            // Aabbs; a few dozen chunk meshes are cheap to always draw.
            NoFrustumCulling,
        ));
    }
    assets.built = true;
}

/// Patches edited cells' terrain id/flags into the data texture. Edits can
/// land the frame the texture is still being created; `pending` retries.
pub fn refresh_on_map_edited(
    mut edited: MessageReader<MapEdited>,
    map: Res<WorldMap>,
    cell_data: Option<Res<TerrainCellData>>,
    mut images: ResMut<Assets<Image>>,
    mut pending: Local<Vec<data::CellId>>,
) {
    for message in edited.read() {
        pending.extend(message.cells.iter().copied());
    }
    if pending.is_empty() {
        return;
    }
    let Some(image) = cell_data.and_then(|data| images.get_mut(&data.0)) else {
        return;
    };
    refresh_cells(image.into_inner(), &map.0, &pending);
    pending.clear();
}

/// Mirrors the tracked player's knowledge into the data texture's a channel;
/// everything is visible with fog off or without a simulation (editor maps).
pub fn apply_fog(
    map: Res<WorldMap>,
    sim: Option<Res<SimState>>,
    fog_enabled: Res<FogOfWarEnabled>,
    cell_data: Option<Res<TerrainCellData>>,
    mut images: ResMut<Assets<Image>>,
    mut applied: Local<bool>,
) {
    let changed = fog_enabled.is_changed()
        || sim.as_ref().is_some_and(|sim| sim.is_changed());
    if !changed && *applied {
        return;
    }
    let Some(image) = cell_data.and_then(|data| images.get_mut(&data.0)) else {
        *applied = false;
        return;
    };
    let cells = map.0.grid.cell_count;
    match sim.as_ref().and_then(|sim| sim.0.tracked_player()) {
        Some(player) if fog_enabled.0 => {
            write_fog(image.into_inner(), cells, |cell| {
                if player.visible_cells.contains(&cell) {
                    2
                } else if player.explored_cells.contains(&cell) {
                    1
                } else {
                    0
                }
            });
        }
        _ => write_fog(image.into_inner(), cells, |_| 2),
    }
    *applied = true;
}

/// Mirrors [`HighlightedCells`] into the data texture's b channel.
pub fn apply_highlight(
    highlighted: Res<HighlightedCells>,
    cell_data: Option<Res<TerrainCellData>>,
    mut images: ResMut<Assets<Image>>,
    mut applied: Local<bool>,
) {
    if !highlighted.is_changed() && *applied {
        return;
    }
    let Some(image) = cell_data.and_then(|data| images.get_mut(&data.0)) else {
        *applied = false;
        return;
    };
    write_highlight(image.into_inner(), &highlighted.0);
    *applied = true;
}
