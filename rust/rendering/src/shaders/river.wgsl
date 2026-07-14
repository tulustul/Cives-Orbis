// River ribbons: scrolling water texture along the flow (U follows arc
// length), soft bank fade across V, vertex-color alpha for delta fade-out.
// Vertices ride the sphere through the globe flatten transform.

#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip
#import bevy_pbr::mesh_view_bindings::globals
#import rendering::fog::{fog_apply, fog_factors_of_status}
#import rendering::globe::{GlobeParams, cell_texel, globe_position}

struct RiverParams {
    tint: vec4<f32>,
    scroll_speed: f32,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> params: RiverParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var water_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var water_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> globe: GlobeParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var cell_data: texture_2d<u32>;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) cell: u32,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) cell: u32,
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
    out.color = vertex.color;
    out.cell = vertex.cell;
    return out;
}

// Fraction of the texture the ribbon width covers, so water detail is not
// squashed across the narrow V axis.
const WIDTH_TEXTURE_FRACTION: f32 = 0.35;
const BANK_FADE: f32 = 0.5;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = vec2<f32>(
        in.uv.x - globals.time * params.scroll_speed,
        in.uv.y * WIDTH_TEXTURE_FRACTION,
    );
    let water = textureSample(water_texture, water_sampler, uv);
    let bank = 1.0 - abs(in.uv.y * 2.0 - 1.0);
    var alpha = smoothstep(0.0, BANK_FADE, bank);
    alpha *= in.color.a;
    let status = textureLoad(cell_data, cell_texel(in.cell), 0).a;
    let color = fog_apply(water.rgb * params.tint.rgb, fog_factors_of_status(status));
    return vec4<f32>(color, alpha);
}
