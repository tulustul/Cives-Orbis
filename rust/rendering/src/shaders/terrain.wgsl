// Globe terrain: every fragment blends the 3 cells of its Delaunay triangle
// by distance to their centers (the direct generalization of the old
// 3-nearest-hex-centers Gaussian blend), sampling the terrain array texture
// triplanarly on the sphere. Animated water, shoreline beach + surf foam,
// and the editor highlight ride along, driven by the cell data texture.

#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip
#import bevy_pbr::mesh_view_bindings::globals
#import rendering::fog::fog_apply
#import rendering::globe::{GlobeParams, cell_texel, globe_position}

struct TerrainParams {
    radius: f32,
    cell_spacing: f32,
    blend_sharpness: f32,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> params: TerrainParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var cell_data: texture_2d<u32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var terrain_textures: texture_2d_array<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var terrain_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> globe: GlobeParams;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) cell_ids: vec3<u32>,
    @location(2) center_a: vec3<f32>,
    @location(3) center_b: vec3<f32>,
    @location(4) center_c: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    // Position on the sphere, before the flatten transform — texture
    // mapping and cell distances stay glued to the sphere while it bends.
    @location(0) sphere_position: vec3<f32>,
    @location(1) @interpolate(flat) cell_ids: vec3<u32>,
    @location(2) center_a: vec3<f32>,
    @location(3) center_b: vec3<f32>,
    @location(4) center_c: vec3<f32>,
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
    out.sphere_position = sphere;
    out.cell_ids = vertex.cell_ids;
    out.center_a = vertex.center_a;
    out.center_b = vertex.center_b;
    out.center_c = vertex.center_c;
    return out;
}

const FLAG_HILLS: u32 = 4u;
const HILLS_DARKEN: f32 = 0.86;
// World size one terrain texture tile covers (≈ one cell spacing).
const TEXTURE_WORLD_SIZE: f32 = 256.0;
// Extra weight contrast across land/water boundaries for tight coastlines.
const WATER_EDGE_POW: f32 = 3.0;
// Triplanar plane-weight sharpening.
const TRIPLANAR_POW: f32 = 4.0;
// Two drifting sample directions make the sea shimmer instead of scrolling.
const SEA_DRIFT_A: vec2<f32> = vec2<f32>(9.0, 4.0);
const SEA_DRIFT_B: vec2<f32> = vec2<f32>(-5.0, 7.5);
const SEA_SECOND_SCALE: f32 = 1.31;

// Coastline: a beach band and traveling foam waves, both driven by a signed
// distance to the shoreline (d_nearest_water_center - d_nearest_land_center,
// in cell spacings; positive on land).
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
const SURF_WIDTH: f32 = 0.6;
const FOAM_BEACH_REACH: f32 = 0.12;
const WAVE_FRONTS: f32 = 2.0;
const WAVE_SPEED: f32 = 0.5;
const CREST_SHARPNESS: f32 = 6.0;
const PHASE_JITTER: f32 = 0.35;

const HIGHLIGHT_COLOR: vec3<f32> = vec3<f32>(1.0, 0.95, 0.5);
const HIGHLIGHT_MIX: f32 = 0.3;

struct Triplanar {
    weights: vec3<f32>,
    uv_x: vec2<f32>,
    uv_y: vec2<f32>,
    uv_z: vec2<f32>,
    ddx_x: vec2<f32>, ddy_x: vec2<f32>,
    ddx_y: vec2<f32>, ddy_y: vec2<f32>,
    ddx_z: vec2<f32>, ddy_z: vec2<f32>,
}

// Plane weights and UVs from the sphere position; gradients are computed
// here, in uniform control flow, so samples inside branches stay legal.
fn triplanar_setup(sphere: vec3<f32>) -> Triplanar {
    var tp: Triplanar;
    let normal = abs(normalize(sphere));
    var weights = pow(normal, vec3<f32>(TRIPLANAR_POW));
    tp.weights = weights / (weights.x + weights.y + weights.z);
    tp.uv_x = sphere.zy / TEXTURE_WORLD_SIZE;
    tp.uv_y = sphere.xz / TEXTURE_WORLD_SIZE;
    tp.uv_z = sphere.xy / TEXTURE_WORLD_SIZE;
    tp.ddx_x = dpdx(tp.uv_x); tp.ddy_x = dpdy(tp.uv_x);
    tp.ddx_y = dpdx(tp.uv_y); tp.ddy_y = dpdy(tp.uv_y);
    tp.ddx_z = dpdx(tp.uv_z); tp.ddy_z = dpdy(tp.uv_z);
    return tp;
}

fn sample_plane(
    layer: u32,
    uv: vec2<f32>,
    ddx: vec2<f32>,
    ddy: vec2<f32>,
) -> vec3<f32> {
    if layer > 1u {
        return textureSampleGrad(terrain_textures, terrain_sampler, uv, i32(layer), ddx, ddy).rgb;
    }
    // Water layers shimmer: two drifting samples averaged.
    let time = globals.time;
    let uv_a = uv + time * SEA_DRIFT_A / TEXTURE_WORLD_SIZE;
    let uv_b = uv * SEA_SECOND_SCALE + time * SEA_DRIFT_B / TEXTURE_WORLD_SIZE;
    let a = textureSampleGrad(terrain_textures, terrain_sampler, uv_a, i32(layer), ddx, ddy).rgb;
    let b = textureSampleGrad(
        terrain_textures,
        terrain_sampler,
        uv_b,
        i32(layer),
        ddx * SEA_SECOND_SCALE,
        ddy * SEA_SECOND_SCALE,
    ).rgb;
    return (a + b) * 0.5;
}

fn terrain_sample(layer: u32, tp: Triplanar) -> vec3<f32> {
    var color = vec3<f32>(0.0);
    if tp.weights.x > 0.02 {
        color += tp.weights.x * sample_plane(layer, tp.uv_x, tp.ddx_x, tp.ddy_x);
    }
    if tp.weights.y > 0.02 {
        color += tp.weights.y * sample_plane(layer, tp.uv_y, tp.ddx_y, tp.ddy_y);
    }
    if tp.weights.z > 0.02 {
        color += tp.weights.z * sample_plane(layer, tp.uv_z, tp.ddx_z, tp.ddy_z);
    }
    return color;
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

// A sheared planar projection of the sphere position: continuous everywhere,
// world-unit scale — good enough to drive foam noise.
fn noise_coords(sphere: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(sphere.x + 0.73 * sphere.z, sphere.y - 0.51 * sphere.z);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let sphere = in.sphere_position;
    let tp = triplanar_setup(sphere);

    // r = terrain id, g = flags, b = highlight (fog arrives in M6).
    var tiles: array<vec4<u32>, 3>;
    tiles[0] = textureLoad(cell_data, cell_texel(in.cell_ids.x), 0);
    tiles[1] = textureLoad(cell_data, cell_texel(in.cell_ids.y), 0);
    tiles[2] = textureLoad(cell_data, cell_texel(in.cell_ids.z), 0);

    var distances: array<f32, 3>;
    distances[0] = distance(sphere, in.center_a) / params.cell_spacing;
    distances[1] = distance(sphere, in.center_b) / params.cell_spacing;
    distances[2] = distance(sphere, in.center_c) / params.cell_spacing;

    var water_count = 0u;
    for (var i = 0; i < 3; i++) {
        if tiles[i].r <= 1u {
            water_count++;
        }
    }
    let mixed_coast = water_count != 0u && water_count != 3u;

    // Nearest land / water centers drive the shoreline distance field.
    var d_land = 1e9;
    var d_water = 1e9;
    var nearest_land_id = 0u;
    var nearest = 0;
    for (var i = 0; i < 3; i++) {
        if distances[i] < distances[nearest] {
            nearest = i;
        }
        if tiles[i].r <= 1u {
            d_water = min(d_water, distances[i]);
        } else if distances[i] < d_land {
            d_land = distances[i];
            nearest_land_id = tiles[i].r;
        }
    }

    var color = vec3<f32>(0.0);
    var total = 0.0;
    // Fog fields blend with the plain Gaussian weights (no coast sharpening)
    // so the fog edge stays smooth across shorelines.
    var explored = 0.0;
    var visible = 0.0;
    var fog_total = 0.0;
    for (var i = 0; i < 3; i++) {
        let smooth_weight = exp(-params.blend_sharpness * distances[i] * distances[i]);
        var weight = smooth_weight;
        if mixed_coast {
            weight = pow(weight, WATER_EDGE_POW);
        }
        var sample = terrain_sample(tiles[i].r, tp);
        if (tiles[i].g & FLAG_HILLS) != 0u {
            sample *= HILLS_DARKEN;
        }
        color += sample * weight;
        total += weight;
        explored += smooth_weight * f32(tiles[i].a >= 1u);
        visible += smooth_weight * f32(tiles[i].a == 2u);
        fog_total += smooth_weight;
    }
    color /= total;
    let fog = vec2<f32>(
        smoothstep(0.25, 0.65, explored / fog_total),
        smoothstep(0.25, 0.65, visible / fog_total),
    );

    if mixed_coast {
        // Positive on land, zero at the shoreline, negative in water.
        let sdf = clamp(d_water - d_land, -SDF_RANGE, SDF_RANGE);

        var beach_mix = smoothstep(BEACH_SEA_REACH, 0.0, sdf)
            * (1.0 - smoothstep(BEACH_FADE_START, BEACH_FADE_END, sdf));
        if nearest_land_id == ARCTIC_ID {
            beach_mix = 0.0;
        }
        let beach = terrain_sample(BEACH_LAYER, tp);
        color = mix(color, beach, beach_mix);

        // 1 at the shoreline, 0 at the seaward edge of the surf zone.
        let noise_p = noise_coords(sphere);
        let shore = 1.0 - clamp(-sdf / SURF_WIDTH, 0.0, 1.0);
        let jitter = value_noise(noise_p * FOAM_NOISE_FREQ) * PHASE_JITTER;
        let travel = fract(shore * WAVE_FRONTS - globals.time * WAVE_SPEED + jitter);
        var foam = pow(travel, CREST_SHARPNESS) * shore;
        // Surf lives on the water side only; it washes out on the beach.
        foam *= 1.0 - smoothstep(0.0, FOAM_BEACH_REACH, sdf);
        let gate = 0.65 * value_noise(noise_p * FOAM_NOISE_FREQ * FOAM_GATE_SCALE)
            + 0.35 * value_noise(noise_p * FOAM_NOISE_FREQ * 7.0);
        foam *= smoothstep(0.2, 0.75, gate);
        color = mix(color, FOAM_COLOR, foam * FOAM_STRENGTH);
    }

    color = fog_apply(color, fog);

    // Editor highlight of the containing cell (exact: nearest center wins).
    // Applied after fog so the brush stays visible over fogged cells.
    if tiles[nearest].b != 0u {
        color = mix(color, HIGHLIGHT_COLOR, HIGHLIGHT_MIX);
    }

    return vec4<f32>(color, 1.0);
}
