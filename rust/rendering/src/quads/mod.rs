//! QuadStore: retained CRUD store of static map quads (decors, and later
//! cities and improvements) rendered as per-chunk baked billboard meshes
//! instead of per-quad entities.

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

use crate::WorldMap;
use crate::globe::{ChunkGrid, GlobeShaderParams, globe_radius};
use crate::terrain::TerrainCellData;

const QUADS_ARRAY_TEXTURE: &str = "textures/decors/array.ktx2";

/// Creates the store sized to the map's chunk grid and the shared chunk
/// material. Runs per created map, before the decor producers; ordered after
/// `terrain::create_cell_data`, whose texture fog sampling shares.
pub fn setup(
    mut commands: Commands,
    map: Res<WorldMap>,
    asset_server: Res<AssetServer>,
    cell_data: Res<TerrainCellData>,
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
    let store = QuadStore::new(ChunkGrid::for_grid(&map.0.grid));
    commands.insert_resource(QuadChunkRenderState::new(
        store.chunk_count(),
        materials.add(QuadsMaterial {
            texture,
            globe: GlobeShaderParams::identity(globe_radius(map.0.grid.cell_count)),
            cell_data: cell_data.0.clone(),
        }),
    ));
    commands.insert_resource(store);
}
