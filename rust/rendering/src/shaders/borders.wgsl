// Player borders, a direct port of the TS politics shaders
// (`src/renderer/politicsDrawer.ts`): edges facing another owner draw a
// two-tone line — inner half primary, outer half secondary — over a faint
// primary territory fill with a shadow falling off from the borders inward.
// Per-instance data rides in the mesh tag: bit 0 owned, bits 1-6 the
// bordered-edge mask, bits 8-15 the palette index. Borders draw on top of
// fog of war with their distinct colors (no sepia — the TS politics layer
// sits outside the fog filter); they only fade out over unexplored tiles,
// whose ownership the player must not learn.

#import bevy_sprite::mesh2d_functions as mesh_functions
#import rendering::fog::fog_factors
#import rendering::hex_drawer::hexd_distances

struct BordersParams {
    player_colors: array<vec4<f32>, 32>,
    map_size: vec2<f32>,
    hex_size: f32,
    border_size: f32,
    shadow_size: f32,
    shadow_strength: f32,
    bg_opacity: f32,
}

@group(2) @binding(0) var<uniform> params: BordersParams;
@group(2) @binding(1) var tile_data: texture_2d<u32>;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    // The hex-local `point` (see hex_drawer.rs), baked into the mesh UVs.
    @location(1) point: vec2<f32>,
    @location(2) @interpolate(flat) tag: u32,
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    out.world_position = mesh_functions::mesh2d_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    out.position = mesh_functions::mesh2d_position_world_to_clip(out.world_position);
    out.point = vertex.uv;
    out.tag = mesh_functions::get_tag(vertex.instance_index);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if (in.tag & 1u) == 0u {
        discard;
    }
    let mask = (in.tag >> 1u) & 0x3fu;
    let player = min((in.tag >> 8u) & 0xffu, 15u);
    let primary = params.player_colors[player * 2u].rgb;
    let secondary = params.player_colors[player * 2u + 1u].rgb;

    let distances = hexd_distances(in.point, mask);
    // The quad spans the hex bounds; clip it to the hexagon so tiles never
    // paint over their neighbours.
    if distances.x > 0.5 {
        discard;
    }
    // 0 at the hex center, 1 on a bordered edge (the TS
    // `1.0 - getFogValue(...)`).
    var value = clamp(2.0 * distances.y, 0.0, 1.0);
    let threshold = 1.0 - params.border_size;
    var color = primary;
    if value > threshold {
        // The solid line: outer half in the secondary color.
        if value - threshold > params.border_size / 2.0 {
            color = secondary;
        }
        value = 1.0;
    } else {
        // The interior: a shadow fading off the borders over a faint fill.
        value = smoothstep(0.0, threshold, value);
        value = (value - (1.0 - params.shadow_size)) * params.shadow_strength;
    }
    value = max(params.bg_opacity, value);

    // fog.x is the smooth explored field: 1 on explored tiles (visible or
    // not), falling to 0 across the boundary into unexplored ones.
    let fog = fog_factors(tile_data, in.world_position.xy, params.map_size, params.hex_size);
    return vec4<f32>(color, value * fog.x);
}
