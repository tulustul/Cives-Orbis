//! The player-borders material: a palette of per-player colors plus the
//! shared tile-data texture for fog sampling.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d};

/// Palette capacity; the tag's player index is 8 bits, but the palette is
/// sized for far more players than games spawn.
pub const MAX_PLAYERS: usize = 16;

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct BordersParams {
    /// Linear primary/secondary per player: `[2i]` / `[2i + 1]`.
    pub player_colors: [Vec4; MAX_PLAYERS * 2],
    pub map_size: Vec2,
    pub hex_size: f32,
    /// The TS politics drawer's zoom-scaled uniforms, written per frame by
    /// `update_borders_zoom`.
    pub border_size: f32,
    pub shadow_size: f32,
    pub shadow_strength: f32,
    pub bg_opacity: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct BordersMaterial {
    #[uniform(0)]
    pub params: BordersParams,
    #[texture(1, sample_type = "u_int")]
    pub tile_data: Handle<Image>,
}

impl Material2d for BordersMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://rendering/shaders/borders.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/borders.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}
