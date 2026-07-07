#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import bevy_sprite::mesh2d_view_bindings::globals
#import rendering::fog::{fog_factors, fog_apply}

struct RiverParams {
    tint: vec4<f32>,
    map_size: vec2<f32>,
    hex_size: f32,
    scroll_speed: f32,
}

@group(2) @binding(0) var<uniform> params: RiverParams;
@group(2) @binding(1) var water_texture: texture_2d<f32>;
@group(2) @binding(2) var water_sampler: sampler;
@group(2) @binding(3) var tile_data: texture_2d<u32>;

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
#ifdef VERTEX_COLORS
    alpha *= in.color.a;
#endif
    let fog = fog_factors(tile_data, in.world_position.xy, params.map_size, params.hex_size);
    return vec4<f32>(fog_apply(water.rgb * params.tint.rgb, fog), alpha);
}
