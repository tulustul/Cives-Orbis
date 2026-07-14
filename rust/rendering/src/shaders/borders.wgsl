// Territory borders overlay: pre-colored geometry (per-cell corner fans and
// boundary bands built on the CPU), bent through the globe flatten transform.

#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip
#import rendering::globe::{GlobeParams, globe_position}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> globe: GlobeParams;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let sphere = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    ).xyz;
    var out: VertexOutput;
    out.clip_position = position_world_to_clip(globe_position(sphere, globe));
    out.color = vertex.color;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}
