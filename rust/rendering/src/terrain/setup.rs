use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::prelude::*;
use bevy::sprite_render::MeshMaterial2d;

use crate::layout::{HEX_SIZE, map_bounds};
use crate::terrain::{TerrainMaterial, TerrainParams, build_tile_data_image};
use crate::{MapScoped, WorldMap};

const TERRAIN_Z: f32 = 0.0;
// const WARP_AMPLITUDE: f32 = 0.4 * HEX_SIZE;
const WARP_AMPLITUDE: f32 = 0.0;
// const WARP_FREQUENCY: f32 = 0.008;
const WARP_FREQUENCY: f32 = 0.0;
const BLEND_SHARPNESS: f32 = 1.3;

/// Array texture with one layer per `terrain_id`; layers past the terrain ids
/// (beach) are paint-only layers used by the shader. Baked with full mip
/// chains by `tools/ktx2.py`, which owns the layer order.
const TERRAIN_ARRAY_TEXTURE: &str = "textures/terrain/array.ktx2";

#[derive(Resource)]
pub struct TerrainAssets {
    texture: Handle<Image>,
    /// Reset by `clear_map_scene` so the next map spawns a fresh quad.
    pub(crate) built: bool,
}

/// Handle to the per-tile data texture, kept so edits can patch it live.
#[derive(Resource)]
pub struct TerrainTileData(pub Handle<Image>);

/// Builds the per-tile data texture at startup; shared by the terrain and
/// minimap materials, so both pick up live edits from one image.
pub fn create_tile_data(mut commands: Commands, map: Res<WorldMap>, mut images: ResMut<Assets<Image>>) {
    let tile_data = images.add(build_tile_data_image(&map.0));
    commands.insert_resource(TerrainTileData(tile_data));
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

/// Waits for the terrain array texture, then spawns the map-covering terrain
/// quad.
pub fn spawn_terrain_when_loaded(
    mut commands: Commands,
    mut assets: ResMut<TerrainAssets>,
    map: Res<WorldMap>,
    tile_data: Res<TerrainTileData>,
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

    let tile_data = tile_data.0.clone();
    let bounds = map_bounds(&map.0);
    let material = materials.add(TerrainMaterial {
        params: TerrainParams {
            map_size: Vec2::new(map.0.width as f32, map.0.height as f32),
            hex_size: HEX_SIZE,
            warp_amp: WARP_AMPLITUDE,
            warp_freq: WARP_FREQUENCY,
            blend_sharpness: BLEND_SHARPNESS,
        },
        tile_data,
        terrain_textures: assets.texture.clone(),
    });
    commands.spawn((
        MapScoped,
        Mesh2d(meshes.add(Rectangle::new(bounds.width(), bounds.height()))),
        MeshMaterial2d(material),
        Transform::from_translation(bounds.center().extend(TERRAIN_Z)),
    ));
    assets.built = true;
}
