// Samples the decors array texture for QuadStore chunk meshes. Per-quad data
// rides in the vertex color, constant across each quad: rgb is a tint
// multiplier, alpha is the texture-array layer index. Fog is sampled
// per-pixel from the shared tile-data texture, so fog changes never require
// a chunk rebake.

#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import rendering::fog::{fog_factors, fog_apply}

struct QuadsParams {
    map_size: vec2<f32>,
    hex_size: f32,
}

@group(2) @binding(0) var quad_texture: texture_2d_array<f32>;
@group(2) @binding(1) var quad_sampler: sampler;
@group(2) @binding(2) var<uniform> params: QuadsParams;
@group(2) @binding(3) var tile_data: texture_2d<u32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let layer = i32(round(in.color.a));
    let sample = textureSample(quad_texture, quad_sampler, in.uv, layer);
    let fog = fog_factors(tile_data, in.world_position.xy, params.map_size, params.hex_size);
    return vec4<f32>(fog_apply(sample.rgb * in.color.rgb, fog), sample.a);
}
