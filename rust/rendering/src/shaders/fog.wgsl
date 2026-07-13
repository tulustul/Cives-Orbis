// Fog of war, shared by every world material (terrain, decor quads, rivers,
// minimap). Ported from the TS mask shader (`src/renderer/fog-of-war.ts`) and
// post filter (`filters/fogOfWarFilter.ts`), with one adaptation: instead of
// CPU-precomputed border bitmasks, the fog status of the six neighbours is
// read straight from the tile-data texture's a channel and the edge masks are
// derived here. The per-hex field `v = dot(p - center, to_n) / dot(to_n, to_n)`
// is 0 at the hex center and exactly 0.5 on the edge shared with neighbour
// `n` from both sides, so the resulting gradient is continuous across hex
// boundaries — no blur pass needed.
//
// All symbols are `fog_`/`FOG_`-prefixed: importers keep their own copies of
// the hex/noise helpers and naga_oil must not collide with them.

#define_import_path rendering::fog

const FOG_SQRT3: f32 = 1.7320508;
// The TS shader's falloff: full fog at the hex center, zero at v = 0.5 (the
// fogged edge), with a plateau of 1 near the center.
const FOG_SHARPNESS: f32 = 1.9;
// Two octaves of world-space jitter make the fog edge irregular instead of
// hexagonal (the TS noise-perturbed `point`). Frequencies are per world unit,
// amplitudes fractions of a hex.
// const FOG_NOISE_FREQ_COARSE: f32 = 0.006;
const FOG_NOISE_FREQ_COARSE: f32 = 0.000;
// const FOG_NOISE_FREQ_FINE: f32 = 0.02;
const FOG_NOISE_FREQ_FINE: f32 = 0.0;
// const FOG_NOISE_AMP_COARSE: f32 = 0.28;
const FOG_NOISE_AMP_COARSE: f32 = 0.0;
// const FOG_NOISE_AMP_FINE: f32 = 0.1;
const FOG_NOISE_AMP_FINE: f32 = 0.0;
// The TS `getFogColor`: sepia at 0.9 * fog, then 50% * fog toward black.
const FOG_SEPIA_STRENGTH: f32 = 0.9;
const FOG_DARKEN: f32 = 0.5;

fn fog_hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn fog_value_noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let frac = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let a = fog_hash21(cell);
    let b = fog_hash21(cell + vec2<f32>(1.0, 0.0));
    let c = fog_hash21(cell + vec2<f32>(0.0, 1.0));
    let d = fog_hash21(cell + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, frac.x), mix(c, d, frac.x), frac.y);
}

fn fog_noise2(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(fog_value_noise(p), fog_value_noise(p + vec2<f32>(37.2, 17.9)));
}

// World position -> fractional axial coordinates (pointy-top, rows toward -Y).
fn fog_world_to_axial(world: vec2<f32>, hex_size: f32) -> vec2<f32> {
    let r = -world.y / (1.5 * hex_size);
    let q = world.x / (FOG_SQRT3 * hex_size) - r / 2.0;
    return vec2<f32>(q, r);
}

fn fog_axial_center(axial: vec2<i32>, hex_size: f32) -> vec2<f32> {
    let q = f32(axial.x);
    let r = f32(axial.y);
    return vec2<f32>(FOG_SQRT3 * hex_size * (q + r / 2.0), -1.5 * hex_size * r);
}

fn fog_axial_round(frac: vec2<f32>) -> vec2<i32> {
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

// Fog status of a hex: 0 unexplored, 1 explored, 2 visible. Out of bounds
// clamps to the nearest edge tile, so the map border carries no fog seam
// (the TS null-neighbour behavior).
fn fog_status(tile_data: texture_2d<u32>, axial: vec2<i32>, map_size: vec2<f32>) -> u32 {
    let col = clamp(axial.x + (axial.y - (axial.y & 1)) / 2, 0, i32(map_size.x) - 1);
    let row = clamp(axial.y, 0, i32(map_size.y) - 1);
    return textureLoad(tile_data, vec2<i32>(col, row), 0).a;
}

// The two smooth coverage fields at a world position: x = explored (0 fades
// to black), y = visible (0 fades to the fogged sepia look). Each field is 1
// deep inside a tile of at least that knowledge level and falls off toward
// edges facing a lower level.
fn fog_factors(
    tile_data: texture_2d<u32>,
    world: vec2<f32>,
    map_size: vec2<f32>,
    hex_size: f32,
) -> vec2<f32> {
    let coarse = (fog_noise2(world * FOG_NOISE_FREQ_COARSE) - 0.5) * FOG_NOISE_AMP_COARSE;
    let fine = (fog_noise2(world * FOG_NOISE_FREQ_FINE) - 0.5) * FOG_NOISE_AMP_FINE;
    let p = world + (coarse + fine) * 2.0 * hex_size;

    let home = fog_axial_round(fog_world_to_axial(p, hex_size));
    let center = fog_axial_center(home, hex_size);
    let status = fog_status(tile_data, home, map_size);

    var neighbours = array<vec2<i32>, 6>(
        vec2<i32>(1, 0), vec2<i32>(1, -1), vec2<i32>(0, -1),
        vec2<i32>(-1, 0), vec2<i32>(-1, 1), vec2<i32>(0, 1),
    );
    var v_explored = 0.0;
    var v_visible = 0.0;
    for (var i = 0; i < 6; i++) {
        let neighbour_status = fog_status(tile_data, home + neighbours[i], map_size);
        if neighbour_status == 2u {
            continue;
        }
        let to_n = fog_axial_center(home + neighbours[i], hex_size) - center;
        let v = max(dot(p - center, to_n) / dot(to_n, to_n), 0.0);
        if neighbour_status == 0u {
            v_explored = max(v_explored, v);
        }
        v_visible = max(v_visible, v);
    }

    var factors = vec2<f32>(0.0);
    if status >= 1u {
        factors.x = clamp(FOG_SHARPNESS - 2.0 * FOG_SHARPNESS * v_explored, 0.0, 1.0);
    }
    if status == 2u {
        factors.y = clamp(FOG_SHARPNESS - 2.0 * FOG_SHARPNESS * v_visible, 0.0, 1.0);
    }
    return factors;
}

// The TS `makeSepia`: classic sepia matrix, lerped by strength.
fn fog_make_sepia(color: vec3<f32>, strength: f32) -> vec3<f32> {
    let sepia = vec3<f32>(
        dot(color, vec3<f32>(0.393, 0.769, 0.189)),
        dot(color, vec3<f32>(0.349, 0.686, 0.168)),
        dot(color, vec3<f32>(0.272, 0.534, 0.131)),
    );
    return color - (color - sepia) * strength;
}

// The TS post filter: out-of-view sepia + darken, unexplored to black.
fn fog_apply(color: vec3<f32>, fog: vec2<f32>) -> vec3<f32> {
    let strength = 1.0 - fog.y;
    var out = fog_make_sepia(color, FOG_SEPIA_STRENGTH * strength);
    out = mix(out, vec3<f32>(0.0), FOG_DARKEN * strength);
    return out * fog.x;
}
