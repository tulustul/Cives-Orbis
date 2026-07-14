// Atmosphere shell: the haze is the air the view ray actually crosses, from
// an exponential density profile between the surface and the top of the air.
// Optical depth — not a fresnel term — is what makes it thick at the limb
// (long grazing chords through dense air), thin at the disc center (one short
// vertical crossing) and, crucially, *fade to nothing* at the top of the
// atmosphere: the chord shrinks to zero there, so the planet dissolves into
// space instead of ending at the mesh silhouette.
//
// The one number that depth needs is the ray's impact parameter `b` — its
// closest approach to the planet's center. Reconstructing the ray in sphere
// space would go wrong the moment the world unrolls: the terrain is pushed
// outward while the air stays put, so the sphere's limb drifts inside the
// rendered silhouette and its bright ring lands on open terrain. So `b` is
// read off the *deformed* frame instead, using the same flatten-aware normal
// the quad decals use: `b = |P|·sin(angle between normal and view)`. That is
// exact on the true sphere and stays welded to the rendered silhouette at
// every flatten value — the limb is drawn where the edge actually is.

#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip
#import bevy_pbr::mesh_view_bindings::view
#import rendering::globe::{GlobeParams, globe_position}

struct AtmosphereParams {
    // rgb = haze tint, a = overall opacity scale.
    tint: vec4<f32>,
    // Top of the atmosphere. Density is negligible here, so the shell's
    // silhouette contributes nothing and the fade into space is smooth.
    outer_radius: f32,
    // Optical depth per world unit of sea-level air.
    density: f32,
    // Altitude over which density falls by 1/e.
    scale_height: f32,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> params: AtmosphereParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> globe: GlobeParams;

// Enough to keep the grazing limb chord — the longest path, through the
// steepest part of the density profile — free of banding.
const STEPS: i32 = 24;

// Flatten value at which the haze is fully gone. Mirrors FLATTEN_LIMIT in
// atmosphere.rs.
const FLATTEN_LIMIT: f32 = 0.9;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    // Undeformed shell position: its length is the radius the ray starts from
    // and its direction feeds the flatten-aware normal.
    @location(1) sphere_position: vec3<f32>,
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let sphere = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    ).xyz;
    let bent = globe_position(sphere, globe);
    var out: VertexOutput;
    out.clip_position = position_world_to_clip(bent);
    out.world_position = bent;
    out.sphere_position = sphere;
    return out;
}

// The air along a ray whose closest approach to the center is `impact`,
// integrated over the exponential profile. The march runs in path length from
// that closest point, where the integrand is smooth — in radius it is
// singular at a grazing limb, which is exactly where the haze matters most.
fn optical_depth(impact: f32, surface_radius: f32) -> f32 {
    if impact >= params.outer_radius {
        return 0.0;
    }
    let far = sqrt(max(params.outer_radius * params.outer_radius - impact * impact, 0.0));
    // A ray that clears the surface is seen through both legs of its chord;
    // one that does not is stopped by the ground, leaving only the near leg.
    var near = -far;
    if impact < surface_radius {
        near = sqrt(max(surface_radius * surface_radius - impact * impact, 0.0));
    }
    let step = (far - near) / f32(STEPS);
    var depth = 0.0;
    for (var i = 0; i < STEPS; i += 1) {
        let along = near + (f32(i) + 0.5) * step;
        let altitude = sqrt(impact * impact + along * along) - surface_radius;
        depth += exp(-max(altitude, 0.0) / params.scale_height) * step;
    }
    return depth * params.density;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let flatten = globe.east_flatten.w;
    // The deformed radial direction: the frame the world is actually drawn
    // in, which is what keeps the limb on the rendered silhouette.
    let normal = normalize(mix(
        normalize(in.sphere_position),
        globe.focus_radius.xyz,
        flatten,
    ));
    let view_direction = normalize(in.world_position - view.world_position);
    let cosine = dot(normal, view_direction);
    let impact = length(in.sphere_position) * sqrt(max(1.0 - cosine * cosine, 0.0));

    // Emerges with curvature: a sphere of air is only ever consistent with a
    // world that is still a ball.
    let strength = 1.0 - smoothstep(0.0, FLATTEN_LIMIT, flatten);
    let alpha = (1.0 - exp(-optical_depth(impact, globe.focus_radius.w)))
        * strength
        * params.tint.a;
    return vec4<f32>(params.tint.rgb, alpha);
}
