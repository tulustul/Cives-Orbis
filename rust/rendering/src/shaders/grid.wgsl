// Cell-grid overlay: one thin ribbon quad per cell edge, carrying a UV whose
// V spans the ribbon width. The fragment feathers alpha toward the ribbon
// edges (the "blur") and paints a white, semitransparent line. Vertices ride
// the sphere through the globe flatten transform.

#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip
#import rendering::globe::{GlobeParams, globe_position}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> globe: GlobeParams;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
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
    out.uv = vertex.uv;
    return out;
}

// Peak opacity at the line center; feathered to 0 at the ribbon edges.
const BASE_ALPHA: f32 = 0.35;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let bank = 1.0 - abs(in.uv.y * 2.0 - 1.0); // 1 at center, 0 at ribbon edges
    let alpha = BASE_ALPHA * smoothstep(0.0, 1.0, bank);
    return vec4<f32>(1.0, 1.0, 1.0, alpha);
}
