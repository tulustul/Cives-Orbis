//! Vertex-colored overlay material for the territory borders mesh.

use bevy::mesh::{Mesh, MeshVertexBufferLayoutRef};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::globe::GlobeShaderParams;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct BordersMaterial {
    /// Flatten state, rewritten every frame by `camera::sync_camera`.
    #[uniform(0)]
    pub globe: GlobeShaderParams,
}

impl Material for BordersMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://rendering/shaders/borders.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/borders.wgsl".into()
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
            Mesh::ATTRIBUTE_COLOR.at_shader_location(1),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}
