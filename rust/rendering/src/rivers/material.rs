//! Scrolling-water material for river ribbon meshes on the globe.

use bevy::mesh::{Mesh, MeshVertexBufferLayoutRef};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::globe::{ATTRIBUTE_ANCHOR_CELL, GlobeShaderParams};

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct RiverParams {
    pub tint: Vec4,
    pub scroll_speed: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct RiverMaterial {
    #[uniform(0)]
    pub params: RiverParams,
    #[texture(1)]
    #[sampler(2)]
    pub water_texture: Handle<Image>,
    /// Flatten state, rewritten every frame by `camera::sync_camera`.
    #[uniform(3)]
    pub globe: GlobeShaderParams,
    /// Per-cell fog statuses (a channel).
    #[texture(4, sample_type = "u_int")]
    pub cell_data: Handle<Image>,
}

impl Material for RiverMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://rendering/shaders/river.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/river.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex_layout = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(2),
            ATTRIBUTE_ANCHOR_CELL.at_shader_location(3),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        // Ribbons are surface-hugging strips; their winding flips with the
        // flow direction, so draw both faces.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}
