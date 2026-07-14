//! The per-cell data texture: a 2048-wide 2D-wrapped 1D layout, texel for
//! `CellId(i)` at `(i % 2048, i / 2048)`. Channels: r = terrain id (array
//! texture layer), g = flags, b = highlight, a = fog status (0 unexplored /
//! 1 explored / 2 visible).

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use data::{CellId, Climate, MapData, SeaLevel, TileData};

/// Fixed texture width; must match `DATA_TEXTURE_WIDTH` in `globe.wgsl`.
pub const DATA_TEXTURE_WIDTH: u32 = 2048;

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

fn texel_offset(cell: CellId) -> usize {
    cell.0 as usize * 4
}

/// Builds the cell data image. Fog starts fully visible (2) until the fog
/// systems (M6) write real statuses. Keeps its CPU-side bytes (MAIN_WORLD)
/// so edits can patch it.
pub fn build_cell_data_image(map: &MapData) -> Image {
    let cells = map.grid.cell_count;
    let rows = cells.div_ceil(DATA_TEXTURE_WIDTH).max(1);
    let mut data = vec![0u8; (DATA_TEXTURE_WIDTH * rows * 4) as usize];
    for cell in map.grid.cells() {
        let tile = map.get(cell);
        let texel = texel_offset(cell);
        data[texel] = terrain_id(tile);
        data[texel + 1] = tile_flags(tile);
        data[texel + 3] = 2;
    }
    Image::new(
        Extent3d {
            width: DATA_TEXTURE_WIDTH,
            height: rows,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Uint,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

/// Rewrites terrain ids and flags of the given cells, leaving the highlight
/// (b) and fog (a) channels untouched.
pub fn refresh_cells(image: &mut Image, map: &MapData, cells: &[CellId]) {
    let data = image
        .data
        .as_mut()
        .expect("cell data image must keep its MAIN_WORLD bytes");
    for &cell in cells {
        let tile = map.get(cell);
        let texel = texel_offset(cell);
        data[texel] = terrain_id(tile);
        data[texel + 1] = tile_flags(tile);
    }
}

/// Overwrites the fog channel from per-cell statuses (0 unexplored /
/// 1 explored / 2 visible).
pub fn write_fog(image: &mut Image, cells: u32, status: impl Fn(CellId) -> u8) {
    let data = image
        .data
        .as_mut()
        .expect("cell data image must keep its MAIN_WORLD bytes");
    for cell in 0..cells {
        data[texel_offset(CellId(cell)) + 3] = status(CellId(cell));
    }
}

/// Overwrites the highlight channel: 1 for `highlighted` cells, 0 elsewhere.
pub fn write_highlight(image: &mut Image, highlighted: &std::collections::HashSet<CellId>) {
    let data = image
        .data
        .as_mut()
        .expect("cell data image must keep its MAIN_WORLD bytes");
    for texel in data.chunks_exact_mut(4) {
        texel[2] = 0;
    }
    for &cell in highlighted {
        data[texel_offset(cell) + 2] = 1;
    }
}
