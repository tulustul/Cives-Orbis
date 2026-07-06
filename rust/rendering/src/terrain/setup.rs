use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite_render::MeshMaterial2d;

use crate::WorldMap;
use crate::layout::{HEX_SIZE, map_bounds};
use crate::terrain::{TerrainMaterial, TerrainParams, build_tile_data_image};

const TERRAIN_Z: f32 = 0.0;
const WARP_AMPLITUDE: f32 = 0.4 * HEX_SIZE;
const WARP_FREQUENCY: f32 = 0.008;
const BLEND_SHARPNESS: f32 = 1.3;
const TEXTURE_SIZE: u32 = 256;

/// Order must match `terrain_id`: the file index is the array layer. Layers
/// past the terrain ids (beach) are paint-only layers used by the shader.
const TERRAIN_TEXTURE_FILES: [&str; 9] = [
    "deepWater",
    "water",
    "tropical",
    "savanna",
    "desert",
    "temperate",
    "tundra",
    "arctic",
    "beach",
];

#[derive(Resource)]
pub struct TerrainAssets {
    handles: Vec<Handle<Image>>,
    built: bool,
}

/// Handle to the per-tile data texture, kept so edits can patch it live.
#[derive(Resource)]
pub struct TerrainTileData(pub Handle<Image>);

pub fn load_terrain_textures(mut commands: Commands, asset_server: Res<AssetServer>) {
    let handles = TERRAIN_TEXTURE_FILES
        .iter()
        .map(|name| asset_server.load(format!("textures/terrain/{name}.png")))
        .collect();
    commands.insert_resource(TerrainAssets {
        handles,
        built: false,
    });
}

/// Waits for the terrain textures, stacks them into one array texture and
/// spawns the map-covering terrain quad.
pub fn spawn_terrain_when_loaded(
    mut commands: Commands,
    mut assets: ResMut<TerrainAssets>,
    map: Res<WorldMap>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if assets.built {
        return;
    }
    if !assets.handles.iter().all(|handle| images.contains(handle)) {
        return;
    }

    let texture_array = build_texture_array(&assets.handles, &images);
    let texture_array = images.add(texture_array);
    let tile_data = images.add(build_tile_data_image(&map.0));
    commands.insert_resource(TerrainTileData(tile_data.clone()));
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
        terrain_textures: texture_array,
    });
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(bounds.width(), bounds.height()))),
        MeshMaterial2d(material),
        Transform::from_translation(bounds.center().extend(TERRAIN_Z)),
    ));
    assets.built = true;
}

fn build_texture_array(handles: &[Handle<Image>], images: &Assets<Image>) -> Image {
    let mut data = Vec::with_capacity((TEXTURE_SIZE * TEXTURE_SIZE * 4) as usize * handles.len());
    for handle in handles {
        let image = images.get(handle).unwrap();
        assert_eq!(image.texture_descriptor.size.width, TEXTURE_SIZE);
        assert_eq!(image.texture_descriptor.size.height, TEXTURE_SIZE);
        assert_eq!(
            image.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb
        );
        data.extend_from_slice(image.data.as_ref().unwrap());
    }
    let mut array = Image::new(
        Extent3d {
            width: TEXTURE_SIZE,
            height: TEXTURE_SIZE,
            depth_or_array_layers: TERRAIN_TEXTURE_FILES.len() as u32,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    array.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    array
}
