//! QuadStore: retained CRUD store of static map quads (decors, and later
//! cities, improvements, units) rendered as per-chunk baked meshes instead of
//! per-quad entities.

mod bake;
mod material;
mod store;

pub use bake::*;
pub use material::*;
pub use store::*;

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::prelude::*;

use crate::layout::HEX_SIZE;
use crate::terrain::TerrainTileData;
use crate::WorldMap;

const QUADS_ARRAY_TEXTURE: &str = "textures/decors/array.ktx2";

/// Systems that insert/update/remove QuadStore quads. The rebake system runs
/// after this set, so producer writes land on screen the same frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct QuadProducersSet;

/// Creates the store sized to the map and the shared chunk material. Runs at
/// startup (not plugin build) because `WorldMap` is inserted after plugins;
/// ordered after `terrain::create_tile_data`, whose texture fog sampling
/// shares.
pub fn setup(
    mut commands: Commands,
    map: Res<WorldMap>,
    asset_server: Res<AssetServer>,
    tile_data: Res<TerrainTileData>,
    mut materials: ResMut<Assets<QuadsMaterial>>,
) {
    let texture = asset_server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.asset_usage = RenderAssetUsages::RENDER_WORLD;
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::ClampToEdge,
                address_mode_v: ImageAddressMode::ClampToEdge,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                ..default()
            });
        })
        .load(QUADS_ARRAY_TEXTURE);
    let store = QuadStore::new(map.0.width, map.0.height);
    commands.insert_resource(QuadChunkRenderState::new(
        store.chunk_count(),
        materials.add(QuadsMaterial {
            texture,
            params: QuadsParams {
                map_size: Vec2::new(map.0.width as f32, map.0.height as f32),
                hex_size: HEX_SIZE,
            },
            tile_data: tile_data.0.clone(),
        }),
    ));
    commands.insert_resource(store);
}
