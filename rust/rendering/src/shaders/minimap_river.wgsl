// Minimap river lines: one flat color with the same one-level, hard-edged
// per-hex fog as minimap.wgsl, so rivers never leak through unexplored black.

#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import rendering::fog::{fog_axial_round, fog_status, fog_world_to_axial}

struct MinimapRiverParams {
    color: vec4<f32>,
    map_size: vec2<f32>,
    hex_size: f32,
}

@group(2) @binding(0) var<uniform> params: MinimapRiverParams;
@group(2) @binding(1) var tile_data: texture_2d<u32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let axial = fog_axial_round(fog_world_to_axial(in.world_position.xy, params.hex_size));
    let status = fog_status(tile_data, axial, params.map_size);
    let color = params.color.rgb * f32(status >= 1u);
    return vec4<f32>(color, params.color.a);
}
