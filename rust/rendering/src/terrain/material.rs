use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::Material2d;

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct TerrainParams {
    pub map_size: Vec2,
    pub hex_size: f32,
    pub warp_amp: f32,
    pub warp_freq: f32,
    pub blend_sharpness: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct TerrainMaterial {
    #[uniform(0)]
    pub params: TerrainParams,
    #[texture(1, sample_type = "u_int")]
    pub tile_data: Handle<Image>,
    #[texture(2, dimension = "2d_array")]
    #[sampler(3)]
    pub terrain_textures: Handle<Image>,
}

impl Material2d for TerrainMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/terrain.wgsl".into()
    }
}
