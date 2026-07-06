// Samples the decors array texture for QuadStore chunk meshes. Per-quad data
// rides in the vertex color, constant across each quad: rgb is a tint
// multiplier, alpha is the texture-array layer index.

#import bevy_sprite::mesh2d_vertex_output::VertexOutput

@group(2) @binding(0) var quad_texture: texture_2d_array<f32>;
@group(2) @binding(1) var quad_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let layer = i32(round(in.color.a));
    let sample = textureSample(quad_texture, quad_sampler, in.uv, layer);
    return vec4<f32>(sample.rgb * in.color.rgb, sample.a);
}
