// Flat-color minimap: containing hex -> palette color, or the owning
// player's primary color for claimed territory. Same hex lookup as
// terrain.wgsl, without domain warp, blending, or textures. Fog of war is
// one-level, flat and hard-edged per hex, matching the minimap's simplified
// style: explored tiles show their normal color, unexplored are black.

#import bevy_sprite::mesh2d_vertex_output::VertexOutput

struct MinimapParams {
    colors: array<vec4<f32>, 9>,
    player_colors: array<vec4<f32>, 16>,
    map_size: vec2<f32>,
    hex_size: f32,
}

@group(2) @binding(0) var<uniform> params: MinimapParams;
@group(2) @binding(1) var tile_data: texture_2d<u32>;
// 0 = unowned, otherwise player index + 1.
@group(2) @binding(2) var owner_data: texture_2d<u32>;

const SQRT3: f32 = 1.7320508;
const FLAG_MOUNTAINS: u32 = 8u;
const MOUNTAIN_COLOR: u32 = 8u;

// World position -> fractional axial coordinates (pointy-top, rows toward -Y).
fn world_to_axial(world: vec2<f32>) -> vec2<f32> {
    let r = -world.y / (1.5 * params.hex_size);
    let q = world.x / (SQRT3 * params.hex_size) - r / 2.0;
    return vec2<f32>(q, r);
}

fn axial_round(frac: vec2<f32>) -> vec2<i32> {
    let x = frac.x;
    let z = frac.y;
    let y = -x - z;
    var rx = round(x);
    var ry = round(y);
    var rz = round(z);
    let dx = abs(rx - x);
    let dy = abs(ry - y);
    let dz = abs(rz - z);
    if dx > dy && dx > dz {
        rx = -ry - rz;
    } else if dy > dz {
        ry = -rx - rz;
    } else {
        rz = -rx - ry;
    }
    return vec2<i32>(i32(rx), i32(rz));
}

// Whether the axial hex lies on the map (offset col/row inside the grid).
fn axial_in_bounds(axial: vec2<i32>) -> bool {
    let col = axial.x + (axial.y - (axial.y & 1)) / 2;
    return col >= 0 && col < i32(params.map_size.x)
        && axial.y >= 0 && axial.y < i32(params.map_size.y);
}

// r = terrain id, g = flags, a = fog status, plus the tile's owner. Callers
// check axial_in_bounds first; off-map fragments are discarded.
fn load_tile(axial: vec2<i32>) -> vec4<u32> {
    let col = axial.x + (axial.y - (axial.y & 1)) / 2;
    let texel = textureLoad(tile_data, vec2<i32>(col, axial.y), 0);
    let owner = textureLoad(owner_data, vec2<i32>(col, axial.y), 0).r;
    return vec4<u32>(texel.r, texel.g, texel.a, owner);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let home = axial_round(world_to_axial(in.world_position.xy));
    // The mesh is a rectangle covering the map's extent; dropping off-map
    // fragments leaves the natural hex zigzag at the edge.
    if !axial_in_bounds(home) {
        discard;
    }
    let tile = load_tile(home);
    // Sea (ids 0-1) wins over land forms; mountains win over climate.
    var color_id = tile.x;
    if tile.x > 1u && (tile.y & FLAG_MOUNTAINS) != 0u {
        color_id = MOUNTAIN_COLOR;
    }
    var color = params.colors[color_id].rgb;
    // Claimed LAND shows the owner instead of the terrain (explored tiles
    // only — the fog factor below blacks out the rest anyway); owned water
    // keeps its sea color so coastlines stay readable.
    if tile.w != 0u && tile.x > 1u {
        color = params.player_colors[min(tile.w - 1u, 15u)].rgb;
    }
    color *= f32(tile.z >= 1u);
    return vec4<f32>(color, 1.0);
}
