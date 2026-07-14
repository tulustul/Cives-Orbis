// Shared globe helpers: the sphere->world flatten transform every
// world-space material's vertex shader routes through, and the cell data
// texture addressing. The CPU mirror lives in `globe/transform.rs` — keep
// the formulas identical.

#define_import_path rendering::globe

// Matches `GlobeShaderParams` (three vec4s, values packed in w).
struct GlobeParams {
    // xyz = unit focus direction, w = sphere radius.
    focus_radius: vec4<f32>,
    // xyz = unit east tangent at the focus, w = flatten factor 0..1.
    east_flatten: vec4<f32>,
    // xyz = unit north tangent at the focus.
    north: vec4<f32>,
}

// Must match terrain::DATA_TEXTURE_WIDTH.
const DATA_TEXTURE_WIDTH: u32 = 2048u;

// Texel of a cell id in the 2D-wrapped 1D cell data texture.
fn cell_texel(id: u32) -> vec2<i32> {
    return vec2<i32>(i32(id % DATA_TEXTURE_WIDTH), i32(id / DATA_TEXTURE_WIDTH));
}

// Sphere-surface world position -> rendered world position: lerp between
// the sphere and its azimuthal-equidistant unrolling onto the plane tangent
// at the camera focus (radially isometric, so distances from the focus and
// the pan speed stay exact at every flatten value).
fn globe_position(position: vec3<f32>, globe: GlobeParams) -> vec3<f32> {
    let flatten = globe.east_flatten.w;
    if flatten <= 0.0 {
        return position;
    }
    let radius = globe.focus_radius.w;
    let focus = globe.focus_radius.xyz;
    let height = length(position);
    let direction = position / height;
    let cos_theta = clamp(dot(direction, focus), -1.0, 1.0);
    let theta = acos(cos_theta);
    let off_axis = direction - focus * cos_theta;
    var tangent = globe.east_flatten.xyz;
    let off_len = length(off_axis);
    if off_len > 1e-6 {
        tangent = off_axis / off_len;
    }
    // Radial height above the sphere (river/decor lift) becomes height
    // above the plane.
    let flat = (focus + tangent * theta) * radius + focus * (height - radius);
    return mix(position, flat, flatten);
}
