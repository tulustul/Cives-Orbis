//! Shared array-texture material for QuadStore chunk meshes.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d};

/// Layer indices into `textures/decors/array.ktx2`. The layer order is owned
/// by `DECOR_LAYERS` in `tools/ktx2.py` and must stay in sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorLayer {
    Mountain = 0,
    TreeTemperate = 1,
    TreeTropical = 2,
}

impl DecorLayer {
    pub fn index(self) -> u16 {
        self as u16
    }
}

/// The hex lookup parameters fog sampling needs (a subset of `TerrainParams`).
#[derive(ShaderType, Debug, Clone, Copy)]
pub struct QuadsParams {
    pub map_size: Vec2,
    pub hex_size: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct QuadsMaterial {
    #[texture(0, dimension = "2d_array")]
    #[sampler(1)]
    pub texture: Handle<Image>,
    #[uniform(2)]
    pub params: QuadsParams,
    #[texture(3, sample_type = "u_int")]
    pub tile_data: Handle<Image>,
}

impl Material2d for QuadsMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/quads.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}
