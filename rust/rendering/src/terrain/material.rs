//! The globe terrain material: custom vertex shader (globe transform) +
//! fragment shader (3-cell distance blend, triplanar terrain textures,
//! shoreline, highlight).

use bevy::mesh::{Mesh, MeshVertexBufferLayoutRef};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::globe::{ATTRIBUTE_CELL_CENTER_A, ATTRIBUTE_CELL_CENTER_B, ATTRIBUTE_CELL_CENTER_C,
    ATTRIBUTE_CELL_IDS, GlobeShaderParams};

#[derive(ShaderType, Debug, Clone, Copy)]
pub struct TerrainParams {
    pub radius: f32,
    pub cell_spacing: f32,
    pub blend_sharpness: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct TerrainMaterial {
    #[uniform(0)]
    pub params: TerrainParams,
    #[texture(1, sample_type = "u_int")]
    pub cell_data: Handle<Image>,
    #[texture(2, dimension = "2d_array")]
    #[sampler(3)]
    pub terrain_textures: Handle<Image>,
    /// Flatten state, rewritten every frame by `camera::sync_camera`.
    #[uniform(4)]
    pub globe: GlobeShaderParams,
}

impl Material for TerrainMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://rendering/shaders/terrain.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/terrain.wgsl".into()
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex_layout = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            ATTRIBUTE_CELL_IDS.at_shader_location(1),
            ATTRIBUTE_CELL_CENTER_A.at_shader_location(2),
            ATTRIBUTE_CELL_CENTER_B.at_shader_location(3),
            ATTRIBUTE_CELL_CENTER_C.at_shader_location(4),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        Ok(())
    }
}
