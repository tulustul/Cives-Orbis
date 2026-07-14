//! Shared array-texture material for QuadStore chunk meshes: billboards
//! anchored to the sphere, bent through the globe transform in the vertex
//! shader and alpha-masked in the fragment (order-independent, no sorting).

use bevy::mesh::{Mesh, MeshVertexAttribute, MeshVertexBufferLayoutRef};
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, VertexFormat,
};
use bevy::shader::ShaderRef;

use crate::globe::{ATTRIBUTE_ANCHOR_CELL, GlobeShaderParams};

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

/// Billboard extrusion from the quad's base point, in world units:
/// x = right offset, y = up offset.
pub const ATTRIBUTE_QUAD_OFFSET: MeshVertexAttribute =
    MeshVertexAttribute::new("QuadOffset", 988541010, VertexFormat::Float32x2);

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct QuadsMaterial {
    #[texture(0, dimension = "2d_array")]
    #[sampler(1)]
    pub texture: Handle<Image>,
    /// Flatten state, rewritten every frame by `camera::sync_camera`.
    #[uniform(2)]
    pub globe: GlobeShaderParams,
    /// Per-cell fog statuses (a channel).
    #[texture(3, sample_type = "u_int")]
    pub cell_data: Handle<Image>,
}

impl Material for QuadsMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://rendering/shaders/quads.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://rendering/shaders/quads.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.5)
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex_layout = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            ATTRIBUTE_QUAD_OFFSET.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(3),
            ATTRIBUTE_ANCHOR_CELL.at_shader_location(4),
        ])?;
        descriptor.vertex.buffers = vec![vertex_layout];
        Ok(())
    }
}
