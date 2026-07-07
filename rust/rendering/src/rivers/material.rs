use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d};

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct RiverParams {
    pub tint: Vec4,
    pub map_size: Vec2,
    pub hex_size: f32,
    pub scroll_speed: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct RiverMaterial {
    #[uniform(0)]
    pub params: RiverParams,
    #[texture(1)]
    #[sampler(2)]
    pub water_texture: Handle<Image>,
    #[texture(3, sample_type = "u_int")]
    pub tile_data: Handle<Image>,
}

impl Material2d for RiverMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/river.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}
