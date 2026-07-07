use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use data::{Climate, MapData, SeaLevel, TileData};

pub const FLAG_FOREST: u8 = 1;
pub const FLAG_WETLANDS: u8 = 2;
pub const FLAG_HILLS: u8 = 4;
pub const FLAG_MOUNTAINS: u8 = 8;

/// Terrain id doubles as the layer index in the terrain texture array.
pub fn terrain_id(tile: &TileData) -> u8 {
    match tile.sea_level {
        SeaLevel::Deep => 0,
        SeaLevel::Shallow => 1,
        SeaLevel::None => match tile.climate {
            Climate::Tropical => 2,
            Climate::Savanna => 3,
            Climate::Desert => 4,
            Climate::Temperate => 5,
            Climate::Tundra => 6,
            Climate::Arctic => 7,
        },
    }
}

fn tile_flags(tile: &TileData) -> u8 {
    let mut flags = 0;
    if tile.forest {
        flags |= FLAG_FOREST;
    }
    if tile.wetlands {
        flags |= FLAG_WETLANDS;
    }
    if tile.land_form == data::LandForm::Hills {
        flags |= FLAG_HILLS;
    }
    if tile.land_form == data::LandForm::Mountains {
        flags |= FLAG_MOUNTAINS;
    }
    flags
}

/// One texel per hex: r = terrain id, g = flags, b = highlight, a = fog
/// status (0 unexplored / 1 explored / 2 visible). Texel (x, y) = tile
/// (x, y). Keeps its CPU-side bytes (MAIN_WORLD) so edits can patch it.
pub fn build_tile_data_image(map: &MapData) -> Image {
    let (width, height) = (map.width, map.height);
    let mut data = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let tile = map.get(x, y);
            let texel = ((y * width + x) * 4) as usize;
            data[texel] = terrain_id(tile);
            data[texel + 1] = tile_flags(tile);
        }
    }
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Uint,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

/// Rewrites terrain ids and flags into an existing tile-data image, leaving
/// the highlight (b) and fog (a) channels untouched.
pub fn refresh_tile_data(image: &mut Image, map: &MapData) {
    let data = image
        .data
        .as_mut()
        .expect("tile data image must keep its MAIN_WORLD bytes");
    for y in 0..map.height {
        for x in 0..map.width {
            let tile = map.get(x, y);
            let texel = ((y * map.width + x) * 4) as usize;
            data[texel] = terrain_id(tile);
            data[texel + 1] = tile_flags(tile);
        }
    }
}
