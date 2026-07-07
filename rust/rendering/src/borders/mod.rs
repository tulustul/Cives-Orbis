//! Player borders (the TS `politicsDrawer`): every owned tile is a HexLayer
//! hex whose edges facing another owner draw a two-tone line — primary color
//! inside, secondary outside — over a faint primary territory fill. Borders
//! keep their distinct colors over fog of war and are hidden on unexplored
//! tiles (see `shaders/borders.wgsl`). Ownership lives in
//! `sim::GameState::tile_owners`; change detection on [`SimState`] drives the
//! refresh, so painting territory in the editor needs no extra signal.

mod material;

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::camera::{MainCamera, orthographic_scale};
use crate::colors::player_color;
use crate::hex_drawer::HexLayer;
use crate::layout::{HEX_SIZE, SQRT3};
use crate::terrain::TerrainTileData;
use crate::{SimState, WorldMap};
pub use material::{BordersMaterial, BordersParams, MAX_PLAYERS};

/// Above the baked decor chunks (`QUADS_Z_BASE` = 10 plus a y-sort term
/// under ~12), below units (20) — border lines stay readable over trees.
const BORDERS_Z: f32 = 15.0;
const SHADOW_STRENGTH: f32 = 1.0;

/// The borders HexLayer plus its shared material. Reset by `clear_map_scene`
/// (the tile entities are `MapScoped`).
#[derive(Resource, Default)]
pub struct BordersLayer {
    layer: Option<HexLayer>,
    material: Option<Handle<BordersMaterial>>,
}

/// Per-tile ownership texture (`R8Uint`, one texel per hex: 0 = unowned,
/// otherwise player index + 1), mirrored from the sim by [`apply_owners`] for
/// materials that color whole tiles by owner (the minimap). The main map's
/// border drawing doesn't use it — per-tile data rides in the mesh tags.
#[derive(Resource)]
pub struct OwnerTileData(pub(crate) Handle<Image>);

/// Builds the (zeroed) ownership texture for a fresh map. In `MapSetupSet`
/// before the minimap setup, which binds it.
pub fn create_owner_data(
    mut commands: Commands,
    map: Res<WorldMap>,
    mut images: ResMut<Assets<Image>>,
) {
    let image = Image::new(
        Extent3d {
            width: map.0.width,
            height: map.0.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0u8; (map.0.width * map.0.height) as usize],
        TextureFormat::R8Uint,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    commands.insert_resource(OwnerTileData(images.add(image)));
}

/// Mirrors sim ownership into [`OwnerTileData`] on any sim change (the
/// `apply_fog` pattern; a ~6 KB rewrite is negligible).
pub fn apply_owners(
    sim: Res<SimState>,
    map: Res<WorldMap>,
    owner_data: Res<OwnerTileData>,
    mut images: ResMut<Assets<Image>>,
) {
    if !sim.is_changed() {
        return;
    }
    let Some(mut image) = images.get_mut(&owner_data.0) else {
        return;
    };
    let data = image
        .data
        .as_mut()
        .expect("owner data image must keep its MAIN_WORLD bytes");
    let width = map.0.width as usize;
    for (x, y) in map.0.coords() {
        let owner = sim.0.tile_owner(x, y).map_or(0, |id| {
            (id.0 as usize).min(MAX_PLAYERS - 1) as u8 + 1
        });
        data[y as usize * width + x as usize] = owner;
    }
}

/// Rebuilds the borders layer from sim ownership on any sim change. The diff
/// in [`HexLayer::sync`] makes unrelated sim changes (unit moves) near-free.
pub fn refresh_borders(
    mut commands: Commands,
    sim: Res<SimState>,
    map: Res<WorldMap>,
    tile_data: Res<TerrainTileData>,
    mut borders: ResMut<BordersLayer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BordersMaterial>>,
) {
    if !sim.is_changed() {
        return;
    }
    let desired = desired_tiles(&sim.0, &map.0);
    let material = borders
        .material
        .get_or_insert_with(|| {
            materials.add(BordersMaterial {
                params: BordersParams {
                    player_colors: build_palette(&sim.0),
                    map_size: Vec2::new(map.0.width as f32, map.0.height as f32),
                    hex_size: HEX_SIZE,
                    border_size: 0.08,
                    shadow_size: 0.5,
                    shadow_strength: SHADOW_STRENGTH,
                    bg_opacity: 0.1,
                },
                tile_data: tile_data.0.clone(),
            })
        })
        .clone();
    let layer = borders.layer.get_or_insert_with(|| HexLayer::new(&mut meshes));
    layer.sync(&mut commands, &desired, &material, BORDERS_Z);
}

/// One tag per owned tile: bit 0 set (owned), bits 1-6 the bordered-edge mask
/// (the TS `1 + (borders << 1)` packing), bits 8-15 the player index. An edge
/// borders wherever the neighbour exists and has a different owner — unowned
/// counts, the map edge does not (the TS null-neighbour rule).
fn desired_tiles(sim: &sim::GameState, map: &data::MapData) -> HashMap<(u32, u32), u32> {
    let mut desired = HashMap::new();
    for (x, y) in map.coords() {
        let Some(owner) = sim.tile_owner(x, y) else {
            continue;
        };
        if owner.0 as usize >= MAX_PLAYERS {
            continue;
        }
        let mut mask = 0u32;
        for (i, direction) in data::TileDirection::ALL.into_iter().enumerate() {
            if let Some((nx, ny)) = map.tile_in_direction(x, y, direction)
                && sim.tile_owner(nx, ny) != Some(owner)
            {
                mask |= 1 << i;
            }
        }
        desired.insert((x, y), 1 | (mask << 1) | (owner.0 << 8));
    }
    desired
}

fn build_palette(sim: &sim::GameState) -> [Vec4; MAX_PLAYERS * 2] {
    let mut palette = [Vec4::ZERO; MAX_PLAYERS * 2];
    for (i, player) in sim.players.iter().take(MAX_PLAYERS).enumerate() {
        palette[i * 2] = linear(&player.primary_color);
        palette[i * 2 + 1] = linear(&player.secondary_color);
    }
    palette
}

fn linear(hex: &str) -> Vec4 {
    Vec4::from_array(player_color(hex).to_linear().to_f32_array())
}

/// The TS politics drawer's `camera.transform$` subscription: border line
/// width, territory shadow and fill opacity scale with pixels per hex width.
pub fn update_borders_zoom(
    borders: Res<BordersLayer>,
    camera: Single<&Projection, With<MainCamera>>,
    mut materials: ResMut<Assets<BordersMaterial>>,
) {
    let Some(handle) = &borders.material else {
        return;
    };
    let hex_px = SQRT3 * HEX_SIZE / orthographic_scale(&camera);
    let border_size = ((140.0 - hex_px) / 400.0).clamp(0.08, 0.5);
    let shadow_size = ((150.0 - hex_px) / 150.0).clamp(0.2, 1.0);
    let bg_opacity = ((70.0 - hex_px) / 150.0).clamp(0.0, 0.3);
    let Some(material) = materials.get(handle) else {
        return;
    };
    if material.params.border_size == border_size
        && material.params.shadow_size == shadow_size
        && material.params.bg_opacity == bg_opacity
    {
        return;
    }
    // get_mut only on change: it flags the material for GPU re-upload.
    let Some(mut material) = materials.get_mut(handle) else {
        return;
    };
    material.params.border_size = border_size;
    material.params.shadow_size = shadow_size;
    material.params.bg_opacity = bg_opacity;
}
