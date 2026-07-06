//! Live tile-data texture updates: terrain edits and brush-highlight overlay.

use bevy::prelude::*;

use crate::terrain::{TerrainTileData, refresh_tile_data};
use crate::{HighlightedTiles, MapEdited, WorldMap};

/// Rewrites the terrain id/flags texels whenever the map was edited. Editing
/// before the terrain quad exists is fine: the texture is built from the
/// current `WorldMap` at that point anyway.
pub fn refresh_on_map_edited(
    mut edits: MessageReader<MapEdited>,
    tile_data: Option<Res<TerrainTileData>>,
    map: Res<WorldMap>,
    mut images: ResMut<Assets<Image>>,
) {
    if edits.is_empty() {
        return;
    }
    edits.clear();
    let Some(tile_data) = tile_data else {
        return;
    };
    let Some(mut image) = images.get_mut(&tile_data.0) else {
        return;
    };
    refresh_tile_data(&mut image, &map.0);
}

/// Mirrors `HighlightedTiles` into the b channel of the tile-data texture.
/// The `pending` flag re-runs the write once the texture exists, so highlights
/// set before terrain setup are not lost.
pub fn apply_highlight(
    highlighted: Res<HighlightedTiles>,
    tile_data: Option<Res<TerrainTileData>>,
    map: Res<WorldMap>,
    mut images: ResMut<Assets<Image>>,
    mut pending: Local<bool>,
) {
    if highlighted.is_changed() {
        *pending = true;
    }
    if !*pending {
        return;
    }
    let Some(tile_data) = tile_data else {
        return;
    };
    let Some(mut image) = images.get_mut(&tile_data.0) else {
        return;
    };
    let data = image
        .data
        .as_mut()
        .expect("tile data image must keep its MAIN_WORLD bytes");
    for texel in 0..(map.0.width * map.0.height) as usize {
        data[texel * 4 + 2] = 0;
    }
    for &(x, y) in &highlighted.0 {
        data[((y * map.0.width + x) * 4 + 2) as usize] = 1;
    }
    *pending = false;
}
