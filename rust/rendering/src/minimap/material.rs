//! Flat-color minimap material: one solid color per hex, looked up from the
//! shared per-tile data texture (so map edits show up live).

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::Material2d;

use crate::borders::MAX_PLAYERS;

/// One palette entry per terrain id (0-7) plus mountains last; the shader
/// hardcodes the same indices.
pub const PALETTE_LEN: usize = 9;

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct MinimapParams {
    /// Linear-space colors indexed by terrain id, mountains last.
    pub colors: [Vec4; PALETTE_LEN],
    /// Linear primary color per player: owned explored tiles show it instead
    /// of the terrain color (the TS minimap's politics coloring).
    pub player_colors: [Vec4; MAX_PLAYERS],
    pub map_size: Vec2,
    pub hex_size: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct MinimapMaterial {
    #[uniform(0)]
    pub params: MinimapParams,
    #[texture(1, sample_type = "u_int")]
    pub tile_data: Handle<Image>,
    #[texture(2, sample_type = "u_int")]
    pub owner_data: Handle<Image>,
}

impl Material2d for MinimapMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/minimap.wgsl".into()
    }
}

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct MinimapRiverParams {
    pub color: Vec4,
    pub map_size: Vec2,
    pub hex_size: f32,
}

/// Flat color with the minimap's per-hex fog, for the river line mesh (a
/// plain `ColorMaterial` would draw rivers over unexplored black).
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct MinimapRiverMaterial {
    #[uniform(0)]
    pub params: MinimapRiverParams,
    #[texture(1, sample_type = "u_int")]
    pub tile_data: Handle<Image>,
}

impl Material2d for MinimapRiverMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/minimap_river.wgsl".into()
    }
}
