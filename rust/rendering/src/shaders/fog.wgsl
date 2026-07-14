// Fog of war styling, shared by every world material. The smooth coverage
// fields are computed per-material (the terrain blends its 3 cell statuses,
// quads and rivers use their anchor cell's status); this library owns the
// look: out-of-view sepia + darken, unexplored to black.

#define_import_path rendering::fog

// The TS `getFogColor`: sepia at 0.9 * fog, then 50% * fog toward black.
const FOG_SEPIA_STRENGTH: f32 = 0.9;
const FOG_DARKEN: f32 = 0.5;

// The TS `makeSepia`: classic sepia matrix, lerped by strength.
fn fog_make_sepia(color: vec3<f32>, strength: f32) -> vec3<f32> {
    let sepia = vec3<f32>(
        dot(color, vec3<f32>(0.393, 0.769, 0.189)),
        dot(color, vec3<f32>(0.349, 0.686, 0.168)),
        dot(color, vec3<f32>(0.272, 0.534, 0.131)),
    );
    return color - (color - sepia) * strength;
}

// fog.x = explored field (0 fades to black), fog.y = visible field (0 fades
// to the fogged sepia look).
fn fog_apply(color: vec3<f32>, fog: vec2<f32>) -> vec3<f32> {
    let strength = 1.0 - fog.y;
    var out = fog_make_sepia(color, FOG_SEPIA_STRENGTH * strength);
    out = mix(out, vec3<f32>(0.0), FOG_DARKEN * strength);
    return out * fog.x;
}

// Hard per-cell factors from a fog status (0 unexplored / 1 explored /
// 2 visible) — for anchored decals like decor quads and river samples.
fn fog_factors_of_status(status: u32) -> vec2<f32> {
    return vec2<f32>(f32(status >= 1u), f32(status == 2u));
}
