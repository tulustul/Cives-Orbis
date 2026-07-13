#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import bevy_sprite::mesh2d_view_bindings::globals
#import rendering::fog::{fog_factors, fog_apply}

struct TerrainParams {
    map_size: vec2<f32>,
    hex_size: f32,
    warp_amp: f32,
    warp_freq: f32,
    blend_sharpness: f32,
}

@group(2) @binding(0) var<uniform> params: TerrainParams;
@group(2) @binding(1) var tile_data: texture_2d<u32>;
@group(2) @binding(2) var terrain_textures: texture_2d_array<f32>;
@group(2) @binding(3) var terrain_sampler: sampler;

const SQRT3: f32 = 1.7320508;
const FLAG_HILLS: u32 = 4u;
const HILLS_DARKEN: f32 = 0.86;
// World size one terrain texture tile covers (≈ one hex width).
const TEXTURE_WORLD_SIZE: f32 = 256.0;
// Extra weight contrast across land/water boundaries for tight coastlines.
const WATER_EDGE_POW: f32 = 3.0;
// Two drifting sample directions make the sea shimmer instead of scrolling.
const SEA_DRIFT_A: vec2<f32> = vec2<f32>(9.0, 4.0);
const SEA_DRIFT_B: vec2<f32> = vec2<f32>(-5.0, 7.5);
const SEA_SECOND_SCALE: f32 = 1.31;

// Coastline: a beach band and traveling foam waves, both driven by a signed
// distance to the shoreline (d_nearest_water_center - d_nearest_land_center,
// in hex radii; positive on land). Continuous at any blend sharpness, and
// band widths below are plain world-unit constants.
const BEACH_LAYER: u32 = 8u;
const ARCTIC_ID: u32 = 7u;
const SDF_RANGE: f32 = 1.0;
const BEACH_SEA_REACH: f32 = -0.05;
const BEACH_FADE_START: f32 = 0.1;
const BEACH_FADE_END: f32 = 0.3;
const FOAM_COLOR: vec3<f32> = vec3<f32>(0.95, 0.98, 1.0);
const FOAM_STRENGTH: f32 = 0.85;
const FOAM_NOISE_FREQ: f32 = 0.02;
const FOAM_GATE_SCALE: f32 = 2.3;
// Surf: wavefronts travel up the shore-distance field, i.e. always
// perpendicular to the coastline, washing onto the beach.
const SURF_WIDTH: f32 = 0.6;
const FOAM_BEACH_REACH: f32 = 0.12;
const WAVE_FRONTS: f32 = 2.0;
const WAVE_SPEED: f32 = 0.5;
const CREST_SHARPNESS: f32 = 6.0;
const PHASE_JITTER: f32 = 0.35;

// Water layers animate; everything else samples statically. Called inside
// non-uniform branches where implicit derivatives are illegal, so the UV
// gradients are computed in uniform control flow and passed in; the drifting
// water UVs share them (their offsets are constant across pixels).
fn terrain_sample(layer: u32, uv: vec2<f32>, uv_ddx: vec2<f32>, uv_ddy: vec2<f32>) -> vec3<f32> {
    if layer > 1u {
        return textureSampleGrad(terrain_textures, terrain_sampler, uv, i32(layer), uv_ddx, uv_ddy).rgb;
    }
    let time = globals.time;
    let uv_a = uv + time * SEA_DRIFT_A / TEXTURE_WORLD_SIZE;
    let uv_b = uv * SEA_SECOND_SCALE + time * SEA_DRIFT_B / TEXTURE_WORLD_SIZE;
    let a = textureSampleGrad(terrain_textures, terrain_sampler, uv_a, i32(layer), uv_ddx, uv_ddy).rgb;
    let b = textureSampleGrad(
        terrain_textures,
        terrain_sampler,
        uv_b,
        i32(layer),
        uv_ddx * SEA_SECOND_SCALE,
        uv_ddy * SEA_SECOND_SCALE,
    ).rgb;
    return (a + b) * 0.5;
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let frac = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let a = hash21(cell);
    let b = hash21(cell + vec2<f32>(1.0, 0.0));
    let c = hash21(cell + vec2<f32>(0.0, 1.0));
    let d = hash21(cell + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, frac.x), mix(c, d, frac.x), frac.y);
}

fn noise2(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(value_noise(p), value_noise(p + vec2<f32>(37.2, 17.9)));
}

// Two octaves of domain warp, output centered on zero.
fn warp_offset(p: vec2<f32>) -> vec2<f32> {
    let coarse = noise2(p * params.warp_freq) - 0.5;
    let fine = noise2(p * params.warp_freq * 2.7 + vec2<f32>(11.3, 29.1)) - 0.5;
    return (coarse * 0.7 + fine * 0.3) * 2.0 * params.warp_amp;
}

// World position -> fractional axial coordinates (pointy-top, rows toward -Y).
fn world_to_axial(world: vec2<f32>) -> vec2<f32> {
    let r = -world.y / (1.5 * params.hex_size);
    let q = world.x / (SQRT3 * params.hex_size) - r / 2.0;
    return vec2<f32>(q, r);
}

fn axial_center(axial: vec2<i32>) -> vec2<f32> {
    let q = f32(axial.x);
    let r = f32(axial.y);
    return vec2<f32>(SQRT3 * params.hex_size * (q + r / 2.0), -1.5 * params.hex_size * r);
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

// r = terrain id, g = flags. Off-map home hexes are discarded in fragment();
// this clamp only serves neighbour loads at the rim, where an edge tile then
// blends with itself so coast/beach math stays seamless.
fn load_tile(axial: vec2<i32>) -> vec2<u32> {
    let col = clamp(
        axial.x + (axial.y - (axial.y & 1)) / 2,
        0,
        i32(params.map_size.x) - 1,
    );
    let row = clamp(axial.y, 0, i32(params.map_size.y) - 1);
    let texel = textureLoad(tile_data, vec2<i32>(col, row), 0);
    return vec2<u32>(texel.r, texel.g);
}

// Editor highlight flag (b channel), read at the unwarped hex so the
// highlighted footprint has crisp hex boundaries.
const HIGHLIGHT_COLOR: vec3<f32> = vec3<f32>(1.0, 0.95, 0.5);
const HIGHLIGHT_MIX: f32 = 0.3;

fn load_highlight(axial: vec2<i32>) -> u32 {
    if !axial_in_bounds(axial) {
        return 0u;
    }
    let col = axial.x + (axial.y - (axial.y & 1)) / 2;
    return textureLoad(tile_data, vec2<i32>(col, axial.y), 0).b;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = in.world_position.xy;
    let warped = world + warp_offset(world);

    let home = axial_round(world_to_axial(warped));
    // The mesh is a rectangle covering the map's extent; dropping fragments
    // whose home hex is off-map leaves the natural hex zigzag at the edge
    // (warped, so the rim wobbles like every interior hex boundary).
    if !axial_in_bounds(home) {
        discard;
    }
    let neighbours = array<vec2<i32>, 6>(
        vec2<i32>(1, 0), vec2<i32>(1, -1), vec2<i32>(0, -1),
        vec2<i32>(-1, 0), vec2<i32>(-1, 1), vec2<i32>(0, 1),
    );

    // Distances to the nearest land and water hex centers over home plus all
    // six neighbours — a continuous shoreline distance field.
    var d_land = 1e9;
    var d_water = 1e9;
    var nearest_land_id = 0u;

    let tile_home = load_tile(home);
    let d_home = length(warped - axial_center(home));
    if tile_home.x <= 1u {
        d_water = d_home;
    } else {
        d_land = d_home;
        nearest_land_id = tile_home.x;
    }

    // Home hex plus the two nearest of its six neighbours drive the blend.
    var best_a = 1e9;
    var best_b = 1e9;
    var axial_a = home;
    var axial_b = home;
    var tile_a = tile_home;
    var tile_b = tile_home;
    for (var i = 0; i < 6; i++) {
        let candidate = home + neighbours[i];
        let tile = load_tile(candidate);
        let distance = length(warped - axial_center(candidate));
        if tile.x <= 1u {
            d_water = min(d_water, distance);
        } else if distance < d_land {
            d_land = distance;
            nearest_land_id = tile.x;
        }
        if distance < best_a {
            best_b = best_a;
            axial_b = axial_a;
            tile_b = tile_a;
            best_a = distance;
            axial_a = candidate;
            tile_a = tile;
        } else if distance < best_b {
            best_b = distance;
            axial_b = candidate;
            tile_b = tile;
        }
    }

    let candidates = array<vec2<i32>, 3>(home, axial_a, axial_b);
    let tiles = array<vec2<u32>, 3>(tile_home, tile_a, tile_b);
    let uv = world / TEXTURE_WORLD_SIZE;
    let uv_ddx = dpdx(uv);
    let uv_ddy = dpdy(uv);

    var water_count = 0u;
    for (var i = 0; i < 3; i++) {
        if tiles[i].x <= 1u {
            water_count++;
        }
    }
    let mixed_coast = water_count != 0u && water_count != 3u;

    var color = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 3; i++) {
        let distance = length(warped - axial_center(candidates[i])) / params.hex_size;
        var weight = exp(-params.blend_sharpness * distance * distance);
        if mixed_coast {
            weight = pow(weight, WATER_EDGE_POW);
        }
        var sample = terrain_sample(tiles[i].x, uv, uv_ddx, uv_ddy);
        if (tiles[i].y & FLAG_HILLS) != 0u {
            sample *= HILLS_DARKEN;
        }
        color += sample * weight;
        total += weight;
    }
    color /= total;

    let coast = d_land < 1e8 && d_water < 1e8;
    if coast {
        // Positive on land, zero at the shoreline, negative in water.
        let sdf = clamp((d_water - d_land) / params.hex_size, -SDF_RANGE, SDF_RANGE);

        var beach_mix = smoothstep(BEACH_SEA_REACH, 0.0, sdf)
            * (1.0 - smoothstep(BEACH_FADE_START, BEACH_FADE_END, sdf));
        if nearest_land_id == ARCTIC_ID {
            beach_mix = 0.0;
        }
        let beach = terrain_sample(BEACH_LAYER, uv, uv_ddx, uv_ddy);
        color = mix(color, beach, beach_mix);

        // 1 at the shoreline, 0 at the seaward edge of the surf zone.
        let shore = 1.0 - clamp(-sdf / SURF_WIDTH, 0.0, 1.0);
        let jitter = value_noise(world * FOAM_NOISE_FREQ) * PHASE_JITTER;
        let travel = fract(shore * WAVE_FRONTS - globals.time * WAVE_SPEED + jitter);
        var foam = pow(travel, CREST_SHARPNESS) * shore;
        // Surf lives on the water side only; it washes out on the beach.
        foam *= 1.0 - smoothstep(0.0, FOAM_BEACH_REACH, sdf);
        let gate = 0.65 * value_noise(world * FOAM_NOISE_FREQ * FOAM_GATE_SCALE)
            + 0.35 * value_noise(world * FOAM_NOISE_FREQ * 7.0);
        foam *= smoothstep(0.2, 0.75, gate);
        color = mix(color, FOAM_COLOR, foam * FOAM_STRENGTH);
    }

    color = fog_apply(color, fog_factors(tile_data, world, params.map_size, params.hex_size));

    // Applied after fog so the editor brush stays visible over fogged tiles.
    if load_highlight(axial_round(world_to_axial(world))) != 0u {
        color = mix(color, HIGHLIGHT_COLOR, HIGHLIGHT_MIX);
    }

    return vec4<f32>(color, 1.0);
}
